use crate::{
    App,
    api::{Error, Result},
    auth::{self, Identity},
    mfa,
};
use axum::{
    Json,
    extract::{Path, Query, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx_core::{query::query, query_as::query_as};
use time::Date;
use uuid::Uuid;

async fn admin(app: &App, headers: &HeaderMap) -> Result<Identity> {
    let user = auth::identity(app, headers).await?;
    if !user.roles.iter().any(|role| role == "ADMIN") {
        return Err(Error::Forbidden);
    }
    Ok(user)
}

#[derive(Serialize)]
pub struct PayrollDocument {
    id: Uuid,
    funcionario_id: Uuid,
    tipo: String,
    ano: Option<i32>,
    parcela: Option<i16>,
    data: Date,
    pagamento: Option<Date>,
    valor_centavos: String,
    descricao: String,
    finalizado: bool,
    cancelado: bool,
    motivo_cancelamento: Option<String>,
    nome_funcionario: String,
    nome_empresa: String,
}
type DocumentRow = (
    Uuid,
    Uuid,
    String,
    Option<i32>,
    Option<i16>,
    Date,
    Option<Date>,
    i64,
    String,
    bool,
    bool,
    Option<String>,
    String,
    String,
);
fn document_output(row: DocumentRow) -> PayrollDocument {
    let (
        id,
        funcionario_id,
        tipo,
        ano,
        parcela,
        data,
        pagamento,
        valor,
        descricao,
        finalizado,
        cancelado,
        motivo_cancelamento,
        nome_funcionario,
        nome_empresa,
    ) = row;
    PayrollDocument {
        id,
        funcionario_id,
        tipo,
        ano,
        parcela,
        data,
        pagamento,
        valor_centavos: valor.to_string(),
        descricao,
        finalizado,
        cancelado,
        motivo_cancelamento,
        nome_funcionario,
        nome_empresa,
    }
}
macro_rules! document_sql { ($suffix:literal) => { concat!("SELECT d.id,d.employee_id,d.kind,d.reference_year,d.installment,d.document_date,c.payment_date,d.amount_cents,d.description,d.finalized_at IS NOT NULL,d.cancelled_at IS NOT NULL,d.cancellation_reason,d.employee_name,d.company_name FROM mock_payroll_documents d LEFT JOIN mock_payroll_closures c ON c.company_id=d.company_id AND c.id=d.closure_id", $suffix) }; }

#[derive(Deserialize)]
pub struct DocumentsQuery {
    funcionario_id: Uuid,
}

pub async fn documents(
    State(app): State<App>,
    headers: HeaderMap,
    Query(input): Query<DocumentsQuery>,
) -> Result<Json<Vec<PayrollDocument>>> {
    let user = admin(&app, &headers).await?;
    let rows: Vec<DocumentRow> = query_as(document_sql!(
        " WHERE d.company_id=$1 AND d.employee_id=$2 ORDER BY d.created_at DESC,d.id LIMIT 201"
    ))
    .bind(user.company_id)
    .bind(input.funcionario_id)
    .fetch_all(&app.db)
    .await?;
    if rows.len() > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(Json(rows.into_iter().map(document_output).collect()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentInput {
    funcionario_id: Uuid,
    tipo: String,
    ano: Option<i32>,
    parcela: Option<i16>,
    data: Date,
    pagamento: Option<Date>,
    valor_centavos: String,
    descricao: String,
    idempotencia: Uuid,
    codigo_mfa: String,
}

pub async fn create_document(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<DocumentInput>, JsonRejection>,
) -> Result<Json<PayrollDocument>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let amount = input
        .valor_centavos
        .parse::<i64>()
        .map_err(|_| Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY))?;
    let description = input.descricao.trim();
    let valid = match input.tipo.as_str() {
        "DECIMO_TERCEIRO" => {
            input.ano.is_some_and(|v| (1900..=9999).contains(&v))
                && input.parcela.is_some_and(|v| [1, 2].contains(&v))
                && input.pagamento.is_none()
                && (1..=999_999_999_999).contains(&amount)
        }
        "COMPLEMENTAR" => {
            input.ano.is_none()
                && input.parcela.is_none()
                && input.pagamento.is_some_and(|v| [5, 20].contains(&v.day()))
                && amount != 0
                && (-999_999_999_999..=999_999_999_999).contains(&amount)
        }
        _ => false,
    };
    if !valid || description.is_empty() || description.len() > 500 {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!("folha-documento:{}:{}", user.company_id, user.id))
        .execute(&mut *tx)
        .await?;
    let employee: Option<(String,)> = query_as(
        "SELECT name FROM mock_payroll_employees WHERE company_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(user.company_id)
    .bind(input.funcionario_id)
    .fetch_optional(&mut *tx)
    .await?;
    let employee_name = employee.ok_or(Error::Missing)?.0;
    let previous: Option<DocumentRow> = query_as(document_sql!(
        " WHERE d.company_id=$1 AND d.actor_id=$2 AND d.idempotency_key=$3"
    ))
    .bind(user.company_id)
    .bind(user.id)
    .bind(input.idempotencia)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(row) = previous {
        if row.1 != input.funcionario_id
            || row.2 != input.tipo
            || row.3 != input.ano
            || row.4 != input.parcela
            || row.5 != input.data
            || row.6 != input.pagamento
            || row.7 != amount
            || row.8 != description
        {
            return Err(Error::Conflict);
        }
        tx.commit().await?;
        return Ok(Json(document_output(row)));
    }
    let closure: Option<Uuid> = if let Some(date) = input.pagamento {
        let row: Option<(Uuid,)> = query_as("SELECT id FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date=$3").bind(user.company_id).bind(input.funcionario_id).bind(date).fetch_optional(&mut *tx).await?;
        Some(row.ok_or(Error::Conflict)?.0)
    } else {
        None
    };
    if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
        tx.commit().await?;
        return Err(Error::Unauthorized);
    }
    let id = Uuid::new_v4();
    let inserted=query("INSERT INTO mock_payroll_documents(id,company_id,employee_id,actor_id,idempotency_key,kind,reference_year,installment,document_date,closure_id,amount_cents,description,employee_name,company_name) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) ON CONFLICT DO NOTHING")
        .bind(id).bind(user.company_id).bind(input.funcionario_id).bind(user.id).bind(input.idempotencia).bind(&input.tipo).bind(input.ano).bind(input.parcela).bind(input.data).bind(closure).bind(amount).bind(description).bind(employee_name).bind(&user.company).execute(&mut *tx).await?;
    if inserted.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
        .bind(user.company_id)
        .bind(user.id)
        .bind(format!("Documento fictício de folha criado ({id})"))
        .execute(&mut *tx)
        .await?;
    let row: DocumentRow = query_as(document_sql!(" WHERE d.company_id=$1 AND d.id=$2"))
        .bind(user.company_id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(document_output(row)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinalizeDocumentInput {
    idempotencia: Uuid,
    codigo_mfa: String,
}
pub async fn finalize_document(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: std::result::Result<Json<FinalizeDocumentInput>, JsonRejection>,
) -> Result<Json<PayrollDocument>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let mut tx = app.db.begin().await?;
    query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!(
            "folha-documento-final:{}:{}",
            user.company_id, user.id
        ))
        .execute(&mut *tx)
        .await?;
    let existing: Option<(Uuid,Option<Uuid>,Option<Uuid>,bool)> = query_as("SELECT actor_id,finalized_by,finalization_key,cancelled_at IS NOT NULL FROM mock_payroll_documents WHERE company_id=$1 AND id=$2 FOR UPDATE").bind(user.company_id).bind(id).fetch_optional(&mut *tx).await?;
    let (creator, actor, key, cancelled) = existing.ok_or(Error::Missing)?;
    if cancelled {
        return Err(Error::Conflict);
    }
    if creator == user.id {
        return Err(Error::Forbidden);
    }
    if actor.is_some() {
        if actor != Some(user.id) || key != Some(input.idempotencia) {
            return Err(Error::Conflict);
        }
    } else {
        let (reused,): (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_documents WHERE company_id=$1 AND finalized_by=$2 AND finalization_key=$3)").bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
        if reused {
            return Err(Error::Conflict);
        }
        if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
            tx.commit().await?;
            return Err(Error::Unauthorized);
        }
        query("UPDATE mock_payroll_documents SET finalized_at=now(),finalized_by=$3,finalization_key=$4 WHERE company_id=$1 AND id=$2").bind(user.company_id).bind(id).bind(user.id).bind(input.idempotencia).execute(&mut *tx).await?;
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!("Documento fictício de folha finalizado ({id})"))
            .execute(&mut *tx)
            .await?;
    }
    let row: DocumentRow = query_as(document_sql!(" WHERE d.company_id=$1 AND d.id=$2"))
        .bind(user.company_id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(document_output(row)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CancelDocumentInput {
    motivo: String,
    idempotencia: Uuid,
    codigo_mfa: String,
}
type CancellationState = (Uuid, bool, Option<Uuid>, Option<Uuid>, Option<String>);

pub async fn cancel_document(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: std::result::Result<Json<CancelDocumentInput>, JsonRejection>,
) -> Result<Json<PayrollDocument>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let reason = input.motivo.trim();
    if reason.is_empty() || reason.len() > 500 {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!(
            "folha-documento-cancel:{}:{}",
            user.company_id, user.id
        ))
        .execute(&mut *tx)
        .await?;
    let existing: Option<CancellationState> = query_as("SELECT actor_id,finalized_at IS NOT NULL,cancelled_by,cancellation_key,cancellation_reason FROM mock_payroll_documents WHERE company_id=$1 AND id=$2 FOR UPDATE").bind(user.company_id).bind(id).fetch_optional(&mut *tx).await?;
    let (creator, finalized, actor, key, previous_reason) = existing.ok_or(Error::Missing)?;
    if creator != user.id {
        return Err(Error::Forbidden);
    }
    if finalized {
        return Err(Error::Conflict);
    }
    if actor.is_some() {
        if actor != Some(user.id)
            || key != Some(input.idempotencia)
            || previous_reason.as_deref() != Some(reason)
        {
            return Err(Error::Conflict);
        }
    } else {
        let (reused,): (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_documents WHERE company_id=$1 AND cancelled_by=$2 AND cancellation_key=$3)").bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
        if reused {
            return Err(Error::Conflict);
        }
        if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
            tx.commit().await?;
            return Err(Error::Unauthorized);
        }
        query("UPDATE mock_payroll_documents SET cancelled_at=now(),cancelled_by=$3,cancellation_key=$4,cancellation_reason=$5 WHERE company_id=$1 AND id=$2").bind(user.company_id).bind(id).bind(user.id).bind(input.idempotencia).bind(reason).execute(&mut *tx).await?;
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!("Rascunho fictício de folha cancelado ({id})"))
            .execute(&mut *tx)
            .await?;
    }
    let row: DocumentRow = query_as(document_sql!(" WHERE d.company_id=$1 AND d.id=$2"))
        .bind(user.company_id)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(document_output(row)))
}

#[derive(Serialize)]
pub struct Employee {
    id: Uuid,
    nome: String,
    salario_centavos: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmployeeInput {
    nome: String,
    salario_centavos: String,
    idempotencia: Uuid,
}

pub async fn employees(State(app): State<App>, headers: HeaderMap) -> Result<Json<Vec<Employee>>> {
    let user = admin(&app, &headers).await?;
    let rows: Vec<(Uuid, String, i64)> = query_as("SELECT id,name,salary_cents FROM mock_payroll_employees WHERE company_id=$1 ORDER BY name,id LIMIT 201")
        .bind(user.company_id).fetch_all(&app.db).await?;
    if rows.len() > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(Json(
        rows.into_iter()
            .map(|(id, nome, salario)| Employee {
                id,
                nome,
                salario_centavos: salario.to_string(),
            })
            .collect(),
    ))
}

pub async fn create_employee(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<EmployeeInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Employee>)> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let name = input.nome.trim();
    let salary = input
        .salario_centavos
        .parse::<i64>()
        .map_err(|_| Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY))?;
    if name.is_empty() || name.len() > 120 || !(1..=999_999_999_999).contains(&salary) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let row: Option<(Uuid, String, i64)> = query_as("INSERT INTO mock_payroll_employees(id,company_id,creator_id,idempotency_key,name,original_name,salary_cents) VALUES($1,$2,$3,$4,$5,$5,$6) ON CONFLICT(company_id,creator_id,idempotency_key) DO NOTHING RETURNING id,name,salary_cents")
        .bind(Uuid::new_v4()).bind(user.company_id).bind(user.id).bind(input.idempotencia).bind(name).bind(salary).fetch_optional(&mut *tx).await?;
    let (id, nome, salario) = if let Some(row) = row {
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,'Funcionário fictício criado')").bind(user.company_id).bind(user.id).execute(&mut *tx).await?;
        row
    } else {
        let existing: (Uuid, String, i64, String) = query_as("SELECT id,name,salary_cents,original_name FROM mock_payroll_employees WHERE company_id=$1 AND creator_id=$2 AND idempotency_key=$3")
            .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
        if existing.3 != name || existing.2 != salary {
            return Err(Error::Conflict);
        }
        (existing.0, existing.1, existing.2)
    };
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(Employee {
            id,
            nome,
            salario_centavos: salario.to_string(),
        }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenameEmployeeInput {
    nome_anterior: String,
    nome: String,
    idempotencia: Uuid,
}

pub async fn rename_employee(
    State(app): State<App>,
    headers: HeaderMap,
    Path(employee_id): Path<Uuid>,
    body: std::result::Result<Json<RenameEmployeeInput>, JsonRejection>,
) -> Result<Json<Employee>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let name = input.nome.trim();
    if name.is_empty()
        || name.len() > 120
        || input.nome_anterior.is_empty()
        || input.nome_anterior.len() > 120
    {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let employee: Option<(String, i64)> = query_as("SELECT name,salary_cents FROM mock_payroll_employees WHERE company_id=$1 AND id=$2 FOR UPDATE")
        .bind(user.company_id).bind(employee_id).fetch_optional(&mut *tx).await?;
    let Some((current, salary)) = employee else {
        return Err(Error::Missing);
    };
    let existing: Option<(Uuid, String, String)> = query_as("SELECT employee_id,previous_name,new_name FROM mock_payroll_employee_name_changes WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
        .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
    if let Some((id, previous, updated)) = existing {
        if id != employee_id || previous != input.nome_anterior || updated != name {
            return Err(Error::Conflict);
        }
    } else {
        if current != input.nome_anterior || current == name {
            return Err(Error::Conflict);
        }
        let created = query("INSERT INTO mock_payroll_employee_name_changes(id,company_id,employee_id,actor_id,idempotency_key,previous_name,new_name) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING")
            .bind(Uuid::new_v4()).bind(user.company_id).bind(employee_id).bind(user.id).bind(input.idempotencia).bind(&current).bind(name).execute(&mut *tx).await?;
        if created.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        query("UPDATE mock_payroll_employees SET name=$3 WHERE company_id=$1 AND id=$2")
            .bind(user.company_id)
            .bind(employee_id)
            .bind(name)
            .execute(&mut *tx)
            .await?;
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!(
                "Nome de funcionário fictício corrigido ({employee_id})"
            ))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(Employee {
        id: employee_id,
        nome: name.to_owned(),
        salario_centavos: salary.to_string(),
    }))
}

#[derive(Deserialize)]
pub struct EntriesQuery {
    funcionario_id: Uuid,
}

#[derive(Deserialize)]
pub struct PreviewQuery {
    funcionario_id: Uuid,
    pagamento: Date,
}

#[derive(Deserialize)]
pub struct ReportQuery {
    pagamento: Date,
}

#[derive(Serialize)]
pub struct ReportRow {
    funcionario_id: Uuid,
    nome: String,
    faltas_injustificadas: i64,
    faltas_justificadas: i64,
    desconto_faltas_centavos: String,
    total_centavos: String,
    ajuste_id: Option<Uuid>,
    situacao: String,
}

type ReportRowDb = (Uuid, String, i64, i64, String, String, Option<Uuid>, String);

pub async fn report(
    State(app): State<App>,
    headers: HeaderMap,
    Query(input): Query<ReportQuery>,
) -> Result<Json<Vec<ReportRow>>> {
    let user = admin(&app, &headers).await?;
    if ![5, 20].contains(&input.pagamento.day()) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut connection = app.db.acquire().await?;
    Ok(Json(
        calculate_report(&mut connection, user.company_id, input.pagamento).await?,
    ))
}

async fn calculate_report(
    connection: &mut sqlx_postgres::PgConnection,
    company_id: Uuid,
    payment_date: Date,
) -> Result<Vec<ReportRow>> {
    let rows: Vec<ReportRowDb> = query_as(r#"
        SELECT e.id,e.name,
          COALESCE(a.unjustified,0),COALESCE(a.justified,0),
          COALESCE(c.absences_cents, COALESCE(a.unjustified,0)::numeric * ((s.salary+15)/30))::text,
          COALESCE(c.total_cents, adj.final_cents, (s.salary/2 + CASE WHEN extract(day FROM $2::date)=5 THEN s.salary%2 ELSE 0 END)::numeric
            + COALESCE(a.production,0) - COALESCE(a.unjustified,0)::numeric * ((s.salary+15)/30) - COALESCE(a.advances,0))::text,
          CASE WHEN c.id IS NULL THEN adj.id ELSE NULL END,
          CASE WHEN c.id IS NULL THEN 'PREVIA' WHEN p.settled_at IS NOT NULL THEN 'LIQUIDADO_MOCK'
            WHEN p.scheduled_at IS NOT NULL THEN 'AGENDADO_MOCK' WHEN p.approved_at IS NOT NULL THEN 'APROVADO_MOCK'
            WHEN p.id IS NOT NULL THEN 'AGUARDANDO_APROVACAO' ELSE 'FECHADA' END
        FROM mock_payroll_employees e
        CROSS JOIN LATERAL (SELECT COALESCE((SELECT salary_cents FROM mock_payroll_salary_changes sc
          WHERE sc.company_id=e.company_id AND sc.employee_id=e.id AND sc.effective_on <= $2
          ORDER BY sc.effective_on DESC LIMIT 1),e.salary_cents) AS salary) s
        LEFT JOIN LATERAL (SELECT count(*) FILTER (WHERE kind='FALTA_INJUSTIFICADA') AS unjustified,
          count(*) FILTER (WHERE kind='FALTA_JUSTIFICADA') AS justified,
          sum(amount_cents) FILTER (WHERE kind='PRODUCAO') AS production,
          sum(amount_cents) FILTER (WHERE kind='ADIANTAMENTO') AS advances
          FROM mock_payroll_entries x WHERE x.company_id=e.company_id AND x.employee_id=e.id AND x.cancelled_at IS NULL
          AND x.occurred_on > CASE WHEN extract(day FROM $2::date)=20 THEN date_trunc('month',$2::date)::date+4
            ELSE (date_trunc('month',$2::date)-interval '1 month')::date+19 END AND x.occurred_on <= $2) a ON true
        LEFT JOIN mock_payroll_closures c ON c.company_id=e.company_id AND c.employee_id=e.id AND c.payment_date=$2
        LEFT JOIN LATERAL (SELECT id,final_cents FROM mock_payroll_adjustments WHERE company_id=e.company_id AND employee_id=e.id AND payment_date=$2 ORDER BY sequence DESC LIMIT 1) adj ON true
        LEFT JOIN mock_payroll_payment_requests p ON p.company_id=c.company_id AND p.closure_id=c.id
        WHERE e.company_id=$1 ORDER BY e.name,e.id LIMIT 201
    "#).bind(company_id).bind(payment_date).fetch_all(&mut *connection).await?;
    if rows.len() > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(rows
        .into_iter()
        .map(
            |(
                funcionario_id,
                nome,
                faltas_injustificadas,
                faltas_justificadas,
                desconto_faltas_centavos,
                total_centavos,
                ajuste_id,
                situacao,
            )| ReportRow {
                funcionario_id,
                nome,
                faltas_injustificadas,
                faltas_justificadas,
                desconto_faltas_centavos,
                total_centavos,
                ajuste_id,
                situacao,
            },
        )
        .collect())
}

#[derive(Serialize, Deserialize)]
pub struct Preview {
    base: String,
    faltas: String,
    adiantamentos: String,
    producao: String,
    total: String,
    ajuste: String,
    justificativa_ajuste: Option<String>,
}
type PreviewInputsDb = (i64, i64, String, String, Option<i64>, Option<String>);
type ClosedPreviewDb = (
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
);
type PreviousClosureDb = (
    Uuid,
    Date,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
);

pub async fn preview(
    State(app): State<App>,
    headers: HeaderMap,
    Query(input): Query<PreviewQuery>,
) -> Result<Json<Preview>> {
    let user = admin(&app, &headers).await?;
    if ![5, 20].contains(&input.pagamento.day()) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut connection = app.db.acquire().await?;
    Ok(Json(
        calculate_preview(
            &mut connection,
            user.company_id,
            input.funcionario_id,
            input.pagamento,
        )
        .await?,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdjustmentInput {
    funcionario_id: Uuid,
    pagamento: Date,
    valor_final_centavos: Option<String>,
    justificativa: String,
    revisao: String,
    idempotencia: Uuid,
    codigo_mfa: String,
}

pub async fn create_adjustment(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<AdjustmentInput>, JsonRejection>,
) -> Result<Json<Preview>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let reason = input.justificativa.trim();
    let final_cents = input
        .valor_final_centavos
        .as_deref()
        .map(str::parse::<i64>)
        .transpose()
        .map_err(|_| Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY))?;
    if ![5, 20].contains(&input.pagamento.day())
        || reason.is_empty()
        || reason.len() > 500
        || final_cents.is_some_and(|v| !(0..=999_999_999_999).contains(&v))
        || input.revisao.len() != 64
    {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!("folha-ajuste:{}:{}", user.company_id, user.id))
        .execute(&mut *tx)
        .await?;
    let employee: Option<(Uuid,)> =
        query_as("SELECT id FROM mock_payroll_employees WHERE company_id=$1 AND id=$2 FOR UPDATE")
            .bind(user.company_id)
            .bind(input.funcionario_id)
            .fetch_optional(&mut *tx)
            .await?;
    if employee.is_none() {
        return Err(Error::Missing);
    }
    let previous: Option<(Uuid, Date, Option<i64>, String, String, String)> = query_as("SELECT employee_id,payment_date,final_cents,justification,review_hash,result_json FROM mock_payroll_adjustments WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
        .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
    if let Some((employee, date, value, old_reason, review, result)) = previous {
        if employee != input.funcionario_id
            || date != input.pagamento
            || value != final_cents
            || old_reason != reason
            || review != input.revisao
        {
            return Err(Error::Conflict);
        }
        let value = serde_json::from_str(&result).map_err(|_| Error::Internal)?;
        tx.commit().await?;
        return Ok(Json(value));
    }
    let (closed,): (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date=$3)")
        .bind(user.company_id).bind(input.funcionario_id).bind(input.pagamento).fetch_one(&mut *tx).await?;
    if closed {
        return Err(Error::Conflict);
    }
    let current = calculate_preview(
        &mut tx,
        user.company_id,
        input.funcionario_id,
        input.pagamento,
    )
    .await?;
    let digest = hex::encode(Sha256::digest(
        serde_json::to_vec(&current).map_err(|_| Error::Internal)?,
    ));
    if digest != input.revisao {
        return Err(Error::Conflict);
    }
    if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
        tx.commit().await?;
        return Err(Error::Unauthorized);
    }
    query("INSERT INTO mock_payroll_adjustments(id,company_id,employee_id,actor_id,idempotency_key,payment_date,final_cents,justification,review_hash) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(Uuid::new_v4()).bind(user.company_id).bind(input.funcionario_id).bind(user.id).bind(input.idempotencia).bind(input.pagamento).bind(final_cents).bind(reason).bind(&input.revisao).execute(&mut *tx).await?;
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
        .bind(user.company_id)
        .bind(user.id)
        .bind(format!(
            "Ajuste fictício da folha ({})",
            input.funcionario_id
        ))
        .execute(&mut *tx)
        .await?;
    let result = calculate_preview(
        &mut tx,
        user.company_id,
        input.funcionario_id,
        input.pagamento,
    )
    .await?;
    query("UPDATE mock_payroll_adjustments SET result_json=$4 WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
        .bind(user.company_id).bind(user.id).bind(input.idempotencia)
        .bind(serde_json::to_string(&result).map_err(|_| Error::Internal)?).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(result))
}

async fn calculate_preview(
    connection: &mut sqlx_postgres::PgConnection,
    company_id: Uuid,
    employee_id: Uuid,
    payment_date: Date,
) -> Result<Preview> {
    // Uma única consulta garante que salário e lançamentos sejam lidos no mesmo snapshot.
    let row: Option<PreviewInputsDb> = query_as("SELECT COALESCE((SELECT salary_cents FROM mock_payroll_salary_changes WHERE company_id=e.company_id AND employee_id=e.id AND effective_on <= $3 ORDER BY effective_on DESC LIMIT 1),e.salary_cents), (SELECT count(*) FROM mock_payroll_entries WHERE company_id=e.company_id AND employee_id=e.id AND cancelled_at IS NULL AND kind='FALTA_INJUSTIFICADA' AND occurred_on > CASE WHEN EXTRACT(DAY FROM $3::date)=20 THEN date_trunc('month',$3::date)::date + 4 ELSE (date_trunc('month',$3::date) - interval '1 month')::date + 19 END AND occurred_on <= $3), COALESCE((SELECT sum(amount_cents)::text FROM mock_payroll_entries WHERE company_id=e.company_id AND employee_id=e.id AND cancelled_at IS NULL AND kind='ADIANTAMENTO' AND occurred_on > CASE WHEN EXTRACT(DAY FROM $3::date)=20 THEN date_trunc('month',$3::date)::date + 4 ELSE (date_trunc('month',$3::date) - interval '1 month')::date + 19 END AND occurred_on <= $3),'0'), COALESCE((SELECT sum(amount_cents)::text FROM mock_payroll_entries WHERE company_id=e.company_id AND employee_id=e.id AND cancelled_at IS NULL AND kind='PRODUCAO' AND occurred_on > CASE WHEN EXTRACT(DAY FROM $3::date)=20 THEN date_trunc('month',$3::date)::date + 4 ELSE (date_trunc('month',$3::date) - interval '1 month')::date + 19 END AND occurred_on <= $3),'0'), (SELECT final_cents FROM mock_payroll_adjustments WHERE company_id=e.company_id AND employee_id=e.id AND payment_date=$3 ORDER BY sequence DESC LIMIT 1), (SELECT CASE WHEN final_cents IS NOT NULL THEN justification END FROM mock_payroll_adjustments WHERE company_id=e.company_id AND employee_id=e.id AND payment_date=$3 ORDER BY sequence DESC LIMIT 1) FROM mock_payroll_employees e WHERE e.company_id=$1 AND e.id=$2")
        .bind(company_id).bind(employee_id).bind(payment_date).fetch_optional(&mut *connection).await?;
    let (salary, absences, advances, production, final_cents, justificativa_ajuste) =
        row.ok_or(Error::Missing)?;
    let advances = advances
        .parse::<i128>()
        .map_err(|_| Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE))?;
    let production = production
        .parse::<i128>()
        .map_err(|_| Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE))?;
    let base = i128::from(
        salary / 2
            + if payment_date.day() == 5 {
                salary % 2
            } else {
                0
            },
    );
    let absences = i128::from((salary + 15) / 30) * i128::from(absences);
    let total = base
        .checked_add(production)
        .and_then(|v| v.checked_sub(absences))
        .and_then(|v| v.checked_sub(advances))
        .ok_or(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE))?;
    let ajuste = final_cents.map_or(0, |v| i128::from(v) - total);
    Ok(Preview {
        base: base.to_string(),
        faltas: absences.to_string(),
        adiantamentos: advances.to_string(),
        producao: production.to_string(),
        total: (total + ajuste).to_string(),
        ajuste: ajuste.to_string(),
        justificativa_ajuste,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClosureInput {
    funcionario_id: Uuid,
    pagamento: Date,
    idempotencia: Uuid,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkPaymentInput {
    pagamento: Date,
    idempotencia: Uuid,
}

#[derive(Serialize)]
pub struct BulkPaymentResult {
    criados: i32,
    ignorados: i32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BulkClosureInput {
    pagamento: Date,
    idempotencia: Uuid,
    revisao: String,
}

pub async fn close_bulk_periods(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<BulkClosureInput>, JsonRejection>,
) -> Result<Json<BulkPaymentResult>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    if ![5, 20].contains(&input.pagamento.day())
        || input.revisao.len() != 64
        || !input
            .revisao
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let batch: Option<(Uuid,)> = query_as("INSERT INTO mock_payroll_bulk_closures(id,company_id,actor_id,idempotency_key,payment_date,report_hash) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT DO NOTHING RETURNING id")
        .bind(Uuid::new_v4()).bind(user.company_id).bind(user.id).bind(input.idempotencia).bind(input.pagamento).bind(&input.revisao).fetch_optional(&mut *tx).await?;
    let Some((batch_id,)) = batch else {
        let (date, hash, criados, ignorados): (Date, String, i32, i32) = query_as("SELECT payment_date,report_hash,created_count,skipped_count FROM mock_payroll_bulk_closures WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
            .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
        if date != input.pagamento || hash != input.revisao {
            return Err(Error::Conflict);
        }
        tx.commit().await?;
        return Ok(Json(BulkPaymentResult { criados, ignorados }));
    };
    // A mesma ordem de bloqueio para todos os lotes evita interbloqueio entre eles.
    let employees: Vec<(Uuid,)> = query_as("SELECT id FROM mock_payroll_employees WHERE company_id=$1 ORDER BY id LIMIT 201 FOR UPDATE")
        .bind(user.company_id).fetch_all(&mut *tx).await?;
    if employees.len() > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    let report = calculate_report(&mut tx, user.company_id, input.pagamento).await?;
    let serialized = serde_json::to_vec(&report).map_err(|_| Error::Internal)?;
    if hex::encode(Sha256::digest(serialized)) != input.revisao {
        return Err(Error::Conflict);
    }
    let mut created = 0i32;
    let mut skipped = 0i32;
    for (employee_id,) in employees {
        let (already_closed,): (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date=$3)")
            .bind(user.company_id).bind(employee_id).bind(input.pagamento).fetch_one(&mut *tx).await?;
        if already_closed {
            skipped += 1;
            continue;
        }
        let value =
            calculate_preview(&mut tx, user.company_id, employee_id, input.pagamento).await?;
        query("INSERT INTO mock_payroll_closures(id,company_id,employee_id,actor_id,idempotency_key,payment_date,base_cents,absences_cents,advances_cents,production_cents,total_cents,adjustment_cents,adjustment_justification) VALUES($1,$2,$3,$4,$5,$6,$7::text::numeric,$8::text::numeric,$9::text::numeric,$10::text::numeric,$11::text::numeric,$12::text::numeric,$13)")
            .bind(Uuid::new_v4()).bind(user.company_id).bind(employee_id).bind(user.id).bind(Uuid::new_v4()).bind(input.pagamento)
            .bind(&value.base).bind(&value.faltas).bind(&value.adiantamentos).bind(&value.producao).bind(&value.total).bind(&value.ajuste).bind(&value.justificativa_ajuste).execute(&mut *tx).await?;
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!(
                "Folha fictícia fechada em lote para funcionário ({employee_id})"
            ))
            .execute(&mut *tx)
            .await?;
        created += 1;
    }
    query("UPDATE mock_payroll_bulk_closures SET created_count=$2,skipped_count=$3 WHERE id=$1")
        .bind(batch_id)
        .bind(created)
        .bind(skipped)
        .execute(&mut *tx)
        .await?;
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
        .bind(user.company_id)
        .bind(user.id)
        .bind(format!(
            "Fechamento fictício em lote ({batch_id}): {created} quinzena(s)"
        ))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(BulkPaymentResult {
        criados: created,
        ignorados: skipped,
    }))
}

pub async fn prepare_bulk_payments(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<BulkPaymentInput>, JsonRejection>,
) -> Result<Json<BulkPaymentResult>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    if ![5, 20].contains(&input.pagamento.day()) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let batch: Option<(Uuid,)> = query_as("INSERT INTO mock_payroll_bulk_preparations(id,company_id,actor_id,idempotency_key,payment_date) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING RETURNING id")
        .bind(Uuid::new_v4()).bind(user.company_id).bind(user.id).bind(input.idempotencia).bind(input.pagamento).fetch_optional(&mut *tx).await?;
    let Some((batch_id,)) = batch else {
        let (date, criados, ignorados): (Date,i32,i32) = query_as("SELECT payment_date,created_count,skipped_count FROM mock_payroll_bulk_preparations WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
            .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
        if date != input.pagamento {
            return Err(Error::Conflict);
        }
        tx.commit().await?;
        return Ok(Json(BulkPaymentResult { criados, ignorados }));
    };
    let closures: Vec<(Uuid,)> = query_as("SELECT id FROM mock_payroll_closures WHERE company_id=$1 AND payment_date=$2 AND total_cents BETWEEN 1 AND 10000000 ORDER BY id LIMIT 201 FOR UPDATE")
        .bind(user.company_id).bind(input.pagamento).fetch_all(&mut *tx).await?;
    let (count,): (i64,) =
        query_as("SELECT count(*) FROM mock_payroll_employees WHERE company_id=$1")
            .bind(user.company_id)
            .fetch_one(&mut *tx)
            .await?;
    if count > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    let mut created = 0i32;
    for (closure_id,) in closures {
        let result = query("INSERT INTO mock_payroll_payment_requests(id,company_id,closure_id,creator_id,idempotency_key) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING")
            .bind(Uuid::new_v4()).bind(user.company_id).bind(closure_id).bind(user.id).bind(Uuid::new_v4()).execute(&mut *tx).await?;
        created += result.rows_affected() as i32;
    }
    let ignored =
        i32::try_from(count).map_err(|_| Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE))? - created;
    query(
        "UPDATE mock_payroll_bulk_preparations SET created_count=$2,skipped_count=$3 WHERE id=$1",
    )
    .bind(batch_id)
    .bind(created)
    .bind(ignored)
    .execute(&mut *tx)
    .await?;
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
        .bind(user.company_id)
        .bind(user.id)
        .bind(format!(
            "Preparação fictícia em lote da folha ({batch_id}): {created} solicitação(ões)"
        ))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(BulkPaymentResult {
        criados: created,
        ignorados: ignored,
    }))
}

#[derive(Serialize)]
pub struct PayrollPayment {
    id: Uuid,
    funcionario_id: Uuid,
    pagamento: Date,
    chave_ficticia: String,
    valor_centavos: String,
    situacao: &'static str,
    pode_aprovar: bool,
    pode_agendar: bool,
    pode_simular_liquidacao: bool,
    envio_bancario: bool,
    agendamento_bancario: bool,
}

type PayrollPaymentRow = (Uuid, Uuid, Date, String, Uuid, Option<Uuid>, bool, bool);
type PayrollApprovalRow = (
    Uuid,
    Date,
    String,
    Uuid,
    Option<Uuid>,
    Option<Uuid>,
    bool,
    bool,
);

fn payment_output(row: PayrollPaymentRow, user: &Identity) -> PayrollPayment {
    let (id, employee, date, amount, creator, approver, scheduled, settled) = row;
    PayrollPayment {
        id,
        funcionario_id: employee,
        pagamento: date,
        chave_ficticia: format!("funcionario-{employee}@exemplo.invalid"),
        valor_centavos: amount,
        situacao: if settled {
            "LIQUIDADO_MOCK"
        } else if scheduled {
            "AGENDADO_MOCK"
        } else if approver.is_some() {
            "APROVADO_MOCK"
        } else {
            "AGUARDANDO_APROVACAO"
        },
        pode_aprovar: approver.is_none() && creator != user.id,
        pode_agendar: approver.is_some() && !scheduled,
        pode_simular_liquidacao: scheduled && !settled,
        envio_bancario: false,
        agendamento_bancario: false,
    }
}

pub async fn get_payroll_payment(
    State(app): State<App>,
    headers: HeaderMap,
    Query(input): Query<PreviewQuery>,
) -> Result<Json<Option<PayrollPayment>>> {
    let user = admin(&app, &headers).await?;
    if ![5, 20].contains(&input.pagamento.day()) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let row: Option<PayrollPaymentRow> = query_as("SELECT p.id,c.employee_id,c.payment_date,c.total_cents::text,p.creator_id,p.approved_by,p.scheduled_at IS NOT NULL,p.settled_at IS NOT NULL FROM mock_payroll_payment_requests p JOIN mock_payroll_closures c ON c.company_id=p.company_id AND c.id=p.closure_id WHERE c.company_id=$1 AND c.employee_id=$2 AND c.payment_date=$3")
        .bind(user.company_id).bind(input.funcionario_id).bind(input.pagamento).fetch_optional(&app.db).await?;
    Ok(Json(row.map(|row| payment_output(row, &user))))
}

pub async fn create_payroll_payment(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<ClosureInput>, JsonRejection>,
) -> Result<(StatusCode, Json<PayrollPayment>)> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    if ![5, 20].contains(&input.pagamento.day()) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let closure: Option<(Uuid, String)> = query_as("SELECT id,total_cents::text FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date=$3 FOR UPDATE")
        .bind(user.company_id).bind(input.funcionario_id).bind(input.pagamento).fetch_optional(&mut *tx).await?;
    let Some((closure_id, amount)) = closure else {
        return Err(Error::Missing);
    };
    let value = amount
        .parse::<i64>()
        .map_err(|_| Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY))?;
    if !(1..=10_000_000).contains(&value) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let inserted: Option<(Uuid,)> = query_as("INSERT INTO mock_payroll_payment_requests(id,company_id,closure_id,creator_id,idempotency_key) VALUES($1,$2,$3,$4,$5) ON CONFLICT DO NOTHING RETURNING id")
        .bind(Uuid::new_v4()).bind(user.company_id).bind(closure_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
    let id = if let Some((id,)) = inserted {
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!(
                "Solicitação fictícia de pagamento da folha criada ({id})"
            ))
            .execute(&mut *tx)
            .await?;
        id
    } else {
        let existing: Option<(Uuid, Uuid)> = query_as("SELECT id,closure_id FROM mock_payroll_payment_requests WHERE company_id=$1 AND creator_id=$2 AND idempotency_key=$3")
            .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
        let Some((id, old_closure)) = existing else {
            return Err(Error::Conflict);
        };
        if old_closure != closure_id {
            return Err(Error::Conflict);
        }
        id
    };
    let row: PayrollPaymentRow = query_as("SELECT p.id,c.employee_id,c.payment_date,c.total_cents::text,p.creator_id,p.approved_by,p.scheduled_at IS NOT NULL,p.settled_at IS NOT NULL FROM mock_payroll_payment_requests p JOIN mock_payroll_closures c ON c.company_id=p.company_id AND c.id=p.closure_id WHERE p.company_id=$1 AND p.id=$2")
        .bind(user.company_id).bind(id).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(payment_output(row, &user))))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovePayrollPayment {
    id: Uuid,
    funcionario_id: Uuid,
    pagamento: Date,
    valor_centavos: String,
    chave_idempotencia: Uuid,
    codigo_mfa: String,
}

pub async fn approve_payroll_payment(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<ApprovePayrollPayment>, JsonRejection>,
) -> Result<Json<PayrollPayment>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let mut tx = app.db.begin().await?;
    let row: Option<PayrollApprovalRow> = query_as("SELECT c.employee_id,c.payment_date,c.total_cents::text,p.creator_id,p.approved_by,p.approval_idempotency_key,p.scheduled_at IS NOT NULL,p.settled_at IS NOT NULL FROM mock_payroll_payment_requests p JOIN mock_payroll_closures c ON c.company_id=p.company_id AND c.id=p.closure_id WHERE p.company_id=$1 AND p.id=$2 FOR UPDATE OF p")
        .bind(user.company_id).bind(input.id).fetch_optional(&mut *tx).await?;
    let Some((employee, date, amount, creator, approved_by, key, scheduled, settled)) = row else {
        return Err(Error::Missing);
    };
    if employee != input.funcionario_id
        || date != input.pagamento
        || amount != input.valor_centavos
        || creator == user.id
    {
        return Err(Error::Conflict);
    }
    if let Some(approver) = approved_by {
        if approver != user.id || key != Some(input.chave_idempotencia) {
            return Err(Error::Conflict);
        }
    } else {
        query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(format!("folha-aprovacao:{}:{}", user.company_id, user.id))
            .execute(&mut *tx)
            .await?;
        let reused: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_payment_requests WHERE company_id=$1 AND approved_by=$2 AND approval_idempotency_key=$3)")
            .bind(user.company_id).bind(user.id).bind(input.chave_idempotencia).fetch_one(&mut *tx).await?;
        if reused.0 {
            return Err(Error::Conflict);
        }
        if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
            tx.commit().await?;
            return Err(Error::Unauthorized);
        }
        let updated = query("UPDATE mock_payroll_payment_requests SET approved_by=$3,approved_at=now(),approval_idempotency_key=$4 WHERE company_id=$1 AND id=$2")
            .bind(user.company_id).bind(input.id).bind(user.id).bind(input.chave_idempotencia).execute(&mut *tx).await?;
        if updated.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!(
                "Solicitação fictícia de pagamento da folha aprovada ({})",
                input.id
            ))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(payment_output(
        (
            input.id,
            employee,
            date,
            amount,
            creator,
            Some(user.id),
            scheduled,
            settled,
        ),
        &user,
    )))
}

type PayrollScheduleRow = (
    Uuid,
    Date,
    String,
    Uuid,
    Option<Uuid>,
    Option<Uuid>,
    Option<Uuid>,
    bool,
);

pub async fn schedule_payroll_payment(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<ApprovePayrollPayment>, JsonRejection>,
) -> Result<Json<PayrollPayment>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let mut tx = app.db.begin().await?;
    let row: Option<PayrollScheduleRow> = query_as("SELECT c.employee_id,c.payment_date,c.total_cents::text,p.creator_id,p.approved_by,p.scheduled_by,p.schedule_idempotency_key,p.settled_at IS NOT NULL FROM mock_payroll_payment_requests p JOIN mock_payroll_closures c ON c.company_id=p.company_id AND c.id=p.closure_id WHERE p.company_id=$1 AND p.id=$2 FOR UPDATE OF p")
        .bind(user.company_id).bind(input.id).fetch_optional(&mut *tx).await?;
    let Some((employee, date, amount, creator, approver, scheduled_by, key, settled)) = row else {
        return Err(Error::Missing);
    };
    if employee != input.funcionario_id
        || date != input.pagamento
        || amount != input.valor_centavos
        || approver.is_none()
    {
        return Err(Error::Conflict);
    }
    if let Some(scheduler) = scheduled_by {
        if scheduler != user.id || key != Some(input.chave_idempotencia) {
            return Err(Error::Conflict);
        }
    } else {
        query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
            .bind(format!("folha-agendamento:{}:{}", user.company_id, user.id))
            .execute(&mut *tx)
            .await?;
        let reused: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_payment_requests WHERE company_id=$1 AND scheduled_by=$2 AND schedule_idempotency_key=$3)").bind(user.company_id).bind(user.id).bind(input.chave_idempotencia).fetch_one(&mut *tx).await?;
        if reused.0 {
            return Err(Error::Conflict);
        }
        if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
            tx.commit().await?;
            return Err(Error::Unauthorized);
        }
        query("UPDATE mock_payroll_payment_requests SET scheduled_by=$3,scheduled_at=now(),schedule_idempotency_key=$4 WHERE company_id=$1 AND id=$2").bind(user.company_id).bind(input.id).bind(user.id).bind(input.chave_idempotencia).execute(&mut *tx).await?;
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!(
                "Agendamento fictício da folha registrado ({})",
                input.id
            ))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(payment_output(
        (
            input.id, employee, date, amount, creator, approver, true, settled,
        ),
        &user,
    )))
}

type PayrollSettlementRow = (
    Uuid,
    Date,
    String,
    Uuid,
    Option<Uuid>,
    bool,
    Option<Uuid>,
    Option<Uuid>,
);

pub async fn settle_payroll_payment(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<ApprovePayrollPayment>, JsonRejection>,
) -> Result<Json<PayrollPayment>> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let mut tx = app.db.begin().await?;
    let row: Option<PayrollSettlementRow> = query_as("SELECT c.employee_id,c.payment_date,c.total_cents::text,p.creator_id,p.approved_by,p.scheduled_at IS NOT NULL,p.settled_by,p.settlement_idempotency_key FROM mock_payroll_payment_requests p JOIN mock_payroll_closures c ON c.company_id=p.company_id AND c.id=p.closure_id WHERE p.company_id=$1 AND p.id=$2 FOR UPDATE OF p")
        .bind(user.company_id).bind(input.id).fetch_optional(&mut *tx).await?;
    let Some((employee, date, amount, creator, approver, scheduled, settled_by, key)) = row else {
        return Err(Error::Missing);
    };
    if employee != input.funcionario_id
        || date != input.pagamento
        || amount != input.valor_centavos
        || approver.is_none()
        || !scheduled
    {
        return Err(Error::Conflict);
    }
    if let Some(actor) = settled_by {
        if actor != user.id || key != Some(input.chave_idempotencia) {
            return Err(Error::Conflict);
        }
    } else {
        query("SELECT pg_advisory_xact_lock(hashtextextended($1,0))")
            .bind(format!("folha-liquidacao:{}:{}", user.company_id, user.id))
            .execute(&mut *tx)
            .await?;
        let reused: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_payment_requests WHERE company_id=$1 AND settled_by=$2 AND settlement_idempotency_key=$3)")
            .bind(user.company_id).bind(user.id).bind(input.chave_idempotencia).fetch_one(&mut *tx).await?;
        if reused.0 {
            return Err(Error::Conflict);
        }
        if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
            tx.commit().await?;
            return Err(Error::Unauthorized);
        }
        query("UPDATE mock_payroll_payment_requests SET settled_by=$3,settled_at=now(),settlement_idempotency_key=$4 WHERE company_id=$1 AND id=$2").bind(user.company_id).bind(input.id).bind(user.id).bind(input.chave_idempotencia).execute(&mut *tx).await?;
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
            .bind(user.company_id)
            .bind(user.id)
            .bind(format!(
                "Liquidação fictícia da folha simulada ({})",
                input.id
            ))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Json(payment_output(
        (
            input.id, employee, date, amount, creator, approver, true, true,
        ),
        &user,
    )))
}

pub async fn get_closure(
    State(app): State<App>,
    headers: HeaderMap,
    Query(input): Query<PreviewQuery>,
) -> Result<Json<Option<Preview>>> {
    let user = admin(&app, &headers).await?;
    if ![5, 20].contains(&input.pagamento.day()) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let row: Option<ClosedPreviewDb> = query_as("SELECT base_cents::text,absences_cents::text,advances_cents::text,production_cents::text,total_cents::text,adjustment_cents::text,adjustment_justification FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date=$3")
        .bind(user.company_id).bind(input.funcionario_id).bind(input.pagamento).fetch_optional(&app.db).await?;
    Ok(Json(row.map(
        |(base, faltas, adiantamentos, producao, total, ajuste, justificativa_ajuste)| Preview {
            base,
            faltas,
            adiantamentos,
            producao,
            total,
            ajuste,
            justificativa_ajuste,
        },
    )))
}

pub async fn close_period(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<ClosureInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Preview>)> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    if ![5, 20].contains(&input.pagamento.day()) {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let employee: Option<(Uuid,)> =
        query_as("SELECT id FROM mock_payroll_employees WHERE company_id=$1 AND id=$2 FOR UPDATE")
            .bind(user.company_id)
            .bind(input.funcionario_id)
            .fetch_optional(&mut *tx)
            .await?;
    if employee.is_none() {
        return Err(Error::Missing);
    }
    let previous: Option<PreviousClosureDb> = query_as("SELECT employee_id,payment_date,base_cents::text,absences_cents::text,advances_cents::text,production_cents::text,total_cents::text,adjustment_cents::text,adjustment_justification FROM mock_payroll_closures WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
        .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
    if let Some((
        employee,
        date,
        base,
        faltas,
        adiantamentos,
        producao,
        total,
        ajuste,
        justificativa_ajuste,
    )) = previous
    {
        if employee != input.funcionario_id || date != input.pagamento {
            return Err(Error::Conflict);
        }
        tx.commit().await?;
        return Ok((
            StatusCode::CREATED,
            Json(Preview {
                base,
                faltas,
                adiantamentos,
                producao,
                total,
                ajuste,
                justificativa_ajuste,
            }),
        ));
    }
    let result = calculate_preview(
        &mut tx,
        user.company_id,
        input.funcionario_id,
        input.pagamento,
    )
    .await?;
    let created = query("INSERT INTO mock_payroll_closures(id,company_id,employee_id,actor_id,idempotency_key,payment_date,base_cents,absences_cents,advances_cents,production_cents,total_cents,adjustment_cents,adjustment_justification) VALUES($1,$2,$3,$4,$5,$6,$7::text::numeric,$8::text::numeric,$9::text::numeric,$10::text::numeric,$11::text::numeric,$12::text::numeric,$13) ON CONFLICT DO NOTHING")
        .bind(Uuid::new_v4()).bind(user.company_id).bind(input.funcionario_id).bind(user.id).bind(input.idempotencia).bind(input.pagamento).bind(&result.base).bind(&result.faltas).bind(&result.adiantamentos).bind(&result.producao).bind(&result.total).bind(&result.ajuste).bind(&result.justificativa_ajuste).execute(&mut *tx).await?;
    if created.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,'Folha fictícia fechada')")
        .bind(user.company_id)
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(result)))
}

#[derive(Serialize)]
pub struct SalaryChange {
    funcionario_id: Uuid,
    vigente_a_partir: Date,
    salario_centavos: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SalaryInput {
    funcionario_id: Uuid,
    vigente_a_partir: Date,
    salario_centavos: String,
    idempotencia: Uuid,
}

pub async fn salary_changes(
    State(app): State<App>,
    headers: HeaderMap,
    Query(input): Query<EntriesQuery>,
) -> Result<Json<Vec<SalaryChange>>> {
    let user = admin(&app, &headers).await?;
    let rows: Vec<(Uuid, Date, i64)> = query_as("SELECT employee_id,effective_on,salary_cents FROM mock_payroll_salary_changes WHERE company_id=$1 AND employee_id=$2 ORDER BY effective_on LIMIT 1001")
        .bind(user.company_id).bind(input.funcionario_id).fetch_all(&app.db).await?;
    if rows.len() > 1000 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(Json(
        rows.into_iter()
            .map(|(funcionario_id, vigente_a_partir, salario)| SalaryChange {
                funcionario_id,
                vigente_a_partir,
                salario_centavos: salario.to_string(),
            })
            .collect(),
    ))
}

pub async fn create_salary_change(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<SalaryInput>, JsonRejection>,
) -> Result<(StatusCode, Json<SalaryChange>)> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let salary = input
        .salario_centavos
        .parse::<i64>()
        .map_err(|_| Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY))?;
    if !(1..=999_999_999_999).contains(&salary) || ![5, 20].contains(&input.vigente_a_partir.day())
    {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let employee: Option<(Uuid,)> =
        query_as("SELECT id FROM mock_payroll_employees WHERE company_id=$1 AND id=$2 FOR UPDATE")
            .bind(user.company_id)
            .bind(input.funcionario_id)
            .fetch_optional(&mut *tx)
            .await?;
    if employee.is_none() {
        return Err(Error::Missing);
    }
    let existing: Option<(Uuid, Date, i64)> = query_as("SELECT employee_id,effective_on,salary_cents FROM mock_payroll_salary_changes WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
        .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
    if let Some((employee, date, amount)) = existing {
        if employee != input.funcionario_id || date != input.vigente_a_partir || amount != salary {
            return Err(Error::Conflict);
        }
    } else {
        if input.vigente_a_partir <= time::OffsetDateTime::now_utc().date() {
            return Err(Error::Conflict);
        }
        let closed: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date >= $3)")
            .bind(user.company_id).bind(input.funcionario_id).bind(input.vigente_a_partir).fetch_one(&mut *tx).await?;
        if closed.0 {
            return Err(Error::Conflict);
        }
        let created = query("INSERT INTO mock_payroll_salary_changes(id,company_id,employee_id,actor_id,idempotency_key,effective_on,salary_cents) VALUES($1,$2,$3,$4,$5,$6,$7) ON CONFLICT DO NOTHING")
            .bind(Uuid::new_v4()).bind(user.company_id).bind(input.funcionario_id).bind(user.id).bind(input.idempotencia).bind(input.vigente_a_partir).bind(salary).execute(&mut *tx).await?;
        if created.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,'Salário fictício alterado')")
            .bind(user.company_id).bind(user.id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(SalaryChange {
            funcionario_id: input.funcionario_id,
            vigente_a_partir: input.vigente_a_partir,
            salario_centavos: salary.to_string(),
        }),
    ))
}
#[derive(Serialize)]
pub struct Entry {
    id: Uuid,
    funcionario_id: Uuid,
    tipo: String,
    data: Date,
    valor_centavos: Option<String>,
    cancelado: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntryInput {
    funcionario_id: Uuid,
    tipo: String,
    data: Date,
    valor_centavos: Option<String>,
    idempotencia: Uuid,
}

pub async fn entries(
    State(app): State<App>,
    headers: HeaderMap,
    Query(input): Query<EntriesQuery>,
) -> Result<Json<Vec<Entry>>> {
    let user = admin(&app, &headers).await?;
    let rows: Vec<(Uuid, Uuid, String, Date, Option<i64>, bool)> = query_as("SELECT id,employee_id,kind,occurred_on,amount_cents,cancelled_at IS NOT NULL FROM mock_payroll_entries WHERE company_id=$1 AND employee_id=$2 ORDER BY occurred_on DESC,id LIMIT 1001")
        .bind(user.company_id).bind(input.funcionario_id).fetch_all(&app.db).await?;
    if rows.len() > 1000 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(Json(
        rows.into_iter()
            .map(|(id, funcionario_id, tipo, data, valor, cancelado)| Entry {
                id,
                funcionario_id,
                tipo,
                data,
                valor_centavos: valor.map(|v| v.to_string()),
                cancelado,
            })
            .collect(),
    ))
}

pub async fn create_entry(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<EntryInput>, JsonRejection>,
) -> Result<(StatusCode, Json<Entry>)> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let value = input
        .valor_centavos
        .as_deref()
        .map(|v| v.parse::<i64>())
        .transpose()
        .map_err(|_| Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY))?;
    let valid = match input.tipo.as_str() {
        "FALTA_INJUSTIFICADA" | "FALTA_JUSTIFICADA" => value.is_none(),
        "ADIANTAMENTO" | "PRODUCAO" => value.is_some_and(|v| (1..=999_999_999_999).contains(&v)),
        _ => false,
    };
    if !valid {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    let exists: Option<(Uuid,)> =
        query_as("SELECT id FROM mock_payroll_employees WHERE company_id=$1 AND id=$2 FOR UPDATE")
            .bind(user.company_id)
            .bind(input.funcionario_id)
            .fetch_optional(&mut *tx)
            .await?;
    if exists.is_none() {
        return Err(Error::Missing);
    }
    let blocked: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date = CASE WHEN extract(day FROM $3::date)<=5 THEN date_trunc('month',$3::date)::date+4 WHEN extract(day FROM $3::date)<=20 THEN date_trunc('month',$3::date)::date+19 ELSE (date_trunc('month',$3::date)+interval '1 month')::date+4 END) AND NOT EXISTS(SELECT 1 FROM mock_payroll_entries WHERE company_id=$1 AND creator_id=$4 AND idempotency_key=$5)")
        .bind(user.company_id).bind(input.funcionario_id).bind(input.data).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
    if blocked.0 {
        return Err(Error::Conflict);
    }
    let inserted: Option<(Uuid,)> = query_as("INSERT INTO mock_payroll_entries(id,company_id,employee_id,creator_id,idempotency_key,kind,occurred_on,amount_cents) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT DO NOTHING RETURNING id")
        .bind(Uuid::new_v4()).bind(user.company_id).bind(input.funcionario_id).bind(user.id).bind(input.idempotencia).bind(&input.tipo).bind(input.data).bind(value).fetch_optional(&mut *tx).await?;
    let id = if let Some((id,)) = inserted {
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,'Lançamento fictício de folha criado')").bind(user.company_id).bind(user.id).execute(&mut *tx).await?;
        id
    } else {
        let existing: Option<(Uuid, Uuid, String, Date, Option<i64>, bool)> = query_as("SELECT id,employee_id,kind,occurred_on,amount_cents,cancelled_at IS NOT NULL FROM mock_payroll_entries WHERE company_id=$1 AND creator_id=$2 AND idempotency_key=$3")
            .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
        let Some((id, employee, kind, date, amount, cancelled)) = existing else {
            return Err(Error::Conflict);
        };
        if employee != input.funcionario_id
            || kind != input.tipo
            || date != input.data
            || amount != value
            || cancelled
        {
            return Err(Error::Conflict);
        }
        id
    };
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        Json(Entry {
            id,
            funcionario_id: input.funcionario_id,
            tipo: input.tipo,
            data: input.data,
            valor_centavos: value.map(|v| v.to_string()),
            cancelado: false,
        }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CancellationInput {
    idempotencia: Uuid,
}

pub async fn cancel_entry(
    State(app): State<App>,
    headers: HeaderMap,
    Path(entry_id): Path<Uuid>,
    body: std::result::Result<Json<CancellationInput>, JsonRejection>,
) -> Result<StatusCode> {
    let user = admin(&app, &headers).await?;
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let mut tx = app.db.begin().await?;
    let exists: Option<(Uuid, Date)> = query_as(
        "SELECT employee_id,occurred_on FROM mock_payroll_entries WHERE company_id=$1 AND id=$2",
    )
    .bind(user.company_id)
    .bind(entry_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((employee_id, occurred_on)) = exists else {
        return Err(Error::Missing);
    };
    let _: (Uuid,) =
        query_as("SELECT id FROM mock_payroll_employees WHERE company_id=$1 AND id=$2 FOR UPDATE")
            .bind(user.company_id)
            .bind(employee_id)
            .fetch_one(&mut *tx)
            .await?;
    let blocked: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM mock_payroll_closures WHERE company_id=$1 AND employee_id=$2 AND payment_date = CASE WHEN extract(day FROM $3::date)<=5 THEN date_trunc('month',$3::date)::date+4 WHEN extract(day FROM $3::date)<=20 THEN date_trunc('month',$3::date)::date+19 ELSE (date_trunc('month',$3::date)+interval '1 month')::date+4 END) AND NOT EXISTS(SELECT 1 FROM mock_payroll_entry_cancellations WHERE company_id=$1 AND actor_id=$4 AND idempotency_key=$5)")
        .bind(user.company_id).bind(employee_id).bind(occurred_on).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
    if blocked.0 {
        return Err(Error::Conflict);
    }
    let inserted: Option<(Uuid,)> = query_as("INSERT INTO mock_payroll_entry_cancellations(company_id,actor_id,idempotency_key,entry_id) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING RETURNING entry_id")
        .bind(user.company_id).bind(user.id).bind(input.idempotencia).bind(entry_id).fetch_optional(&mut *tx).await?;
    if inserted.is_none() {
        let (existing,): (Uuid,) = query_as("SELECT entry_id FROM mock_payroll_entry_cancellations WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
            .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
        if existing != entry_id {
            return Err(Error::Conflict);
        }
    } else {
        let changed = query("UPDATE mock_payroll_entries SET cancelled_at=now(),cancelled_by=$1 WHERE company_id=$2 AND id=$3 AND cancelled_at IS NULL")
            .bind(user.id).bind(user.company_id).bind(entry_id).execute(&mut *tx).await?;
        if changed.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,'Lançamento fictício de folha cancelado')")
            .bind(user.company_id).bind(user.id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
