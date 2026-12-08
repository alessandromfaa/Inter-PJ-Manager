use crate::{
    App,
    api::{Error, Result},
    auth, mfa,
};
use axum::{
    Json,
    extract::{Path, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode},
};
use serde::{Deserialize, Serialize};
use sqlx_core::{query::query, query_as::query_as};
use uuid::Uuid;

#[derive(Serialize)]
pub struct Employee {
    id: Uuid,
    nome: String,
}

#[derive(Serialize)]
pub struct Suggestion {
    funcionario_id: Uuid,
    nome_atual: String,
    nome_sugerido: String,
}

pub async fn suggestions(
    State(app): State<App>,
    headers: HeaderMap,
) -> Result<Json<Vec<Suggestion>>> {
    let user = receipt_user(&app, &headers).await?;
    let rows: Vec<(Uuid, String, String)> = query_as("SELECT e.id,e.name,min(b.inter_description) FROM receipt_employees e JOIN bank_transactions b ON b.company_id=e.company_id AND b.inter_current AND trim(b.inter_title) ILIKE 'Pix enviado' AND b.inter_description IS NOT NULL AND position(lower(trim(e.name)) in lower(b.inter_description)) > 0 WHERE e.company_id=$1 AND e.active GROUP BY e.id,e.name HAVING count(DISTINCT b.inter_description)=1 AND min(b.inter_description)<>e.name AND length(trim(min(b.inter_description))) BETWEEN 1 AND 120 ORDER BY e.name LIMIT 201")
        .bind(user.company_id).fetch_all(&app.db).await?;
    if rows.len() > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(Json(
        rows.into_iter()
            .map(|(funcionario_id, nome_atual, nome_sugerido)| Suggestion {
                funcionario_id,
                nome_atual,
                nome_sugerido,
            })
            .collect(),
    ))
}

pub async fn employees(State(app): State<App>, headers: HeaderMap) -> Result<Json<Vec<Employee>>> {
    let user = receipt_user(&app, &headers).await?;
    let rows: Vec<(Uuid, String)> = query_as("SELECT id,name FROM receipt_employees WHERE company_id=$1 AND active ORDER BY name,id LIMIT 201")
        .bind(user.company_id).fetch_all(&app.db).await?;
    if rows.len() > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(Json(
        rows.into_iter()
            .map(|(id, nome)| Employee { id, nome })
            .collect(),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeInput {
    funcionario_id: Option<Uuid>,
    nome_anterior: Option<String>,
    nome: String,
    idempotencia: Uuid,
    codigo_mfa: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApproveInput {
    idempotencia: Uuid,
    codigo_mfa: String,
}

#[derive(Serialize)]
pub struct Change {
    id: Uuid,
    funcionario_id: Uuid,
    nome_anterior: Option<String>,
    nome: String,
    pode_aprovar: bool,
}

type ApprovalRow = (
    Uuid,
    Uuid,
    Option<String>,
    String,
    Option<Uuid>,
    Option<Uuid>,
);

async fn admin(app: &App, headers: &HeaderMap) -> Result<auth::Identity> {
    let user = auth::identity(app, headers).await?;
    if !user.roles.iter().any(|r| r == "ADMIN") {
        return Err(Error::Forbidden);
    }
    Ok(user)
}

async fn receipt_user(app: &App, headers: &HeaderMap) -> Result<auth::Identity> {
    let user = auth::identity(app, headers).await?;
    if !user
        .roles
        .iter()
        .any(|role| matches!(role.as_str(), "ADMIN" | "RECEIPT_EDITOR"))
    {
        return Err(Error::Forbidden);
    }
    Ok(user)
}

pub async fn changes(State(app): State<App>, headers: HeaderMap) -> Result<Json<Vec<Change>>> {
    let user = receipt_user(&app, &headers).await?;
    let designated: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM receipt_company_authority WHERE company_id=$1 AND approver_id=$2)")
        .bind(user.company_id).bind(user.id).fetch_one(&app.db).await?;
    let rows: Vec<(Uuid, Uuid, Option<String>, String, Uuid)> = query_as("SELECT id,employee_id,previous_name,new_name,actor_id FROM receipt_employee_changes WHERE company_id=$1 AND approved_at IS NULL ORDER BY created_at,id LIMIT 201")
        .bind(user.company_id).fetch_all(&app.db).await?;
    if rows.len() > 200 {
        return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
    }
    Ok(Json(
        rows.into_iter()
            .map(|(id, funcionario_id, nome_anterior, nome, actor)| Change {
                id,
                funcionario_id,
                nome_anterior,
                nome,
                pode_aprovar: actor != user.id
                    && designated.0
                    && user.roles.iter().any(|role| role == "ADMIN"),
            })
            .collect(),
    ))
}

pub async fn request_change(
    State(app): State<App>,
    headers: HeaderMap,
    body: std::result::Result<Json<ChangeInput>, JsonRejection>,
) -> Result<Json<Change>> {
    let user = receipt_user(&app, &headers).await?;
    if user.roles.iter().any(|role| role == "ADMIN")
        || !user.roles.iter().any(|role| role == "RECEIPT_EDITOR")
    {
        return Err(Error::Forbidden);
    }
    let designated: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM receipt_company_authority WHERE company_id=$1 AND requester_id=$2)")
        .bind(user.company_id).bind(user.id).fetch_one(&app.db).await?;
    if !designated.0 {
        return Err(Error::Forbidden);
    }
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let name = input.nome.trim();
    if name.is_empty()
        || name.chars().count() > 120
        || name.chars().any(char::is_control)
        || input.funcionario_id.is_some() != input.nome_anterior.is_some()
    {
        return Err(Error::Invalid(StatusCode::UNPROCESSABLE_ENTITY));
    }
    let mut tx = app.db.begin().await?;
    query("SELECT pg_advisory_xact_lock(hashtextextended($1::text,0))")
        .bind(input.idempotencia)
        .execute(&mut *tx)
        .await?;
    let existing: Option<(Uuid, Uuid, Option<String>, String, Uuid)> = query_as("SELECT id,employee_id,previous_name,new_name,actor_id FROM receipt_employee_changes WHERE company_id=$1 AND actor_id=$2 AND idempotency_key=$3")
        .bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_optional(&mut *tx).await?;
    if let Some((id, employee, previous, new_name, actor)) = existing {
        if input.funcionario_id.is_some_and(|x| x != employee)
            || previous != input.nome_anterior
            || new_name != name
        {
            return Err(Error::Conflict);
        }
        tx.commit().await?;
        return Ok(Json(Change {
            id,
            funcionario_id: employee,
            nome_anterior: previous,
            nome: new_name,
            pode_aprovar: actor != user.id,
        }));
    }
    let employee = input.funcionario_id.unwrap_or_else(Uuid::new_v4);
    if let Some(ref previous) = input.nome_anterior {
        let current: Option<(String,)> = query_as("SELECT name FROM receipt_employees WHERE company_id=$1 AND id=$2 AND active FOR UPDATE").bind(user.company_id).bind(employee).fetch_optional(&mut *tx).await?;
        if current.as_ref().map(|r| &r.0) != Some(previous) || previous == name {
            return Err(Error::Conflict);
        }
    }
    if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
        tx.commit().await?;
        return Err(Error::Forbidden);
    }
    let id = Uuid::new_v4();
    query("INSERT INTO receipt_employee_changes(id,company_id,actor_id,idempotency_key,employee_id,previous_name,new_name) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(user.company_id).bind(user.id).bind(input.idempotencia).bind(employee).bind(&input.nome_anterior).bind(name).execute(&mut *tx).await?;
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,'Alteração de funcionário para recibo solicitada')").bind(user.company_id).bind(user.id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(Change {
        id,
        funcionario_id: employee,
        nome_anterior: input.nome_anterior,
        nome: name.to_owned(),
        pode_aprovar: false,
    }))
}

pub async fn approve_change(
    State(app): State<App>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    body: std::result::Result<Json<ApproveInput>, JsonRejection>,
) -> Result<Json<Employee>> {
    let user = admin(&app, &headers).await?;
    let designated: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM receipt_company_authority WHERE company_id=$1 AND approver_id=$2)")
        .bind(user.company_id).bind(user.id).fetch_one(&app.db).await?;
    if !designated.0 {
        return Err(Error::Forbidden);
    }
    let Json(input) = body.map_err(|e| Error::Invalid(e.status()))?;
    let mut tx = app.db.begin().await?;
    let row: Option<ApprovalRow> = query_as("SELECT actor_id,employee_id,previous_name,new_name,approved_by,approval_key FROM receipt_employee_changes WHERE company_id=$1 AND id=$2 FOR UPDATE")
        .bind(user.company_id).bind(id).fetch_optional(&mut *tx).await?;
    let Some((actor, employee, previous, name, approved_by, approval_key)) = row else {
        return Err(Error::Missing);
    };
    let valid_requester: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM receipt_company_authority WHERE company_id=$1 AND requester_id=$2 AND approver_id=$3)")
        .bind(user.company_id).bind(actor).bind(user.id).fetch_one(&mut *tx).await?;
    if !valid_requester.0 {
        return Err(Error::Forbidden);
    }
    if actor == user.id {
        return Err(Error::Forbidden);
    }
    if approved_by.is_some() {
        if approved_by != Some(user.id) || approval_key != Some(input.idempotencia) {
            return Err(Error::Conflict);
        }
        tx.commit().await?;
        return Ok(Json(Employee {
            id: employee,
            nome: name,
        }));
    }
    let reused: (bool,) = query_as("SELECT EXISTS(SELECT 1 FROM receipt_employee_changes WHERE company_id=$1 AND approved_by=$2 AND approval_key=$3)").bind(user.company_id).bind(user.id).bind(input.idempotencia).fetch_one(&mut *tx).await?;
    if reused.0 {
        return Err(Error::Conflict);
    }
    if !mfa::consume_code(&mut tx, &app, &user, &input.codigo_mfa).await? {
        tx.commit().await?;
        return Err(Error::Forbidden);
    }
    query("SELECT pg_advisory_xact_lock(hashtextextended($1::text,27))")
        .bind(user.company_id)
        .execute(&mut *tx)
        .await?;
    if previous.is_none() {
        let (count,): (i64,) =
            query_as("SELECT count(*) FROM receipt_employees WHERE company_id=$1 AND active")
                .bind(user.company_id)
                .fetch_one(&mut *tx)
                .await?;
        if count >= 200 {
            return Err(Error::Invalid(StatusCode::PAYLOAD_TOO_LARGE));
        }
    }
    let updated = if let Some(old) = previous {
        query("UPDATE receipt_employees SET name=$4 WHERE company_id=$1 AND id=$2 AND name=$3 AND active AND NOT EXISTS(SELECT 1 FROM receipt_employees WHERE company_id=$1 AND lower(trim(name))=lower(trim($4)) AND id<>$2)")
            .bind(user.company_id).bind(employee).bind(old).bind(&name).execute(&mut *tx).await?
    } else {
        query("INSERT INTO receipt_employees(id,company_id,name) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(employee).bind(user.company_id).bind(&name).execute(&mut *tx).await?
    };
    if updated.rows_affected() != 1 {
        return Err(Error::Conflict);
    }
    query("UPDATE receipt_employee_changes SET approved_by=$3,approval_key=$4,approved_at=now() WHERE company_id=$1 AND id=$2")
        .bind(user.company_id).bind(id).bind(user.id).bind(input.idempotencia).execute(&mut *tx).await?;
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,'Alteração de funcionário para recibo aprovada')").bind(user.company_id).bind(user.id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(Employee {
        id: employee,
        nome: name,
    }))
}
