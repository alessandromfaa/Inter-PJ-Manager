use super::*;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use sqlx_core::query_as::query_as;
use tower::ServiceExt;

struct ReceiptProductionStub;
#[async_trait::async_trait]
impl crate::application::BankProvider for ReceiptProductionStub {
    fn environment(&self) -> &'static str {
        "PRODUCTION"
    }
    async fn pix_charge(
        &self,
        _: Uuid,
        _: crate::domain::pix::Txid,
    ) -> std::result::Result<
        crate::domain::pix::PixCharge,
        crate::infrastructure::banking::inter::BankError,
    > {
        Err(crate::infrastructure::banking::inter::BankError::Mock)
    }
    async fn snapshot(
        &self,
        _: Uuid,
    ) -> std::result::Result<
        crate::domain::Dashboard,
        crate::infrastructure::banking::inter::BankError,
    > {
        Err(crate::infrastructure::banking::inter::BankError::Mock)
    }
}

// A URL, o nome do banco e a origem são fixos ou validados antes de gravar.
async fn chamada(
    app: &Router,
    path: &str,
    cookie: &str,
    body: Option<Value>,
    origin: &str,
) -> axum::response::Response {
    let mut request = Request::builder().uri(path).header(header::COOKIE, cookie);
    let payload = if let Some(v) = body {
        request = request
            .method("POST")
            .header(header::ORIGIN, origin)
            .header("x-pj-request", "1")
            .header(header::CONTENT_TYPE, "application/json");
        Body::from(v.to_string())
    } else {
        Body::empty()
    };
    app.clone()
        .oneshot(request.body(payload).unwrap())
        .await
        .unwrap()
}

#[tokio::test]
async fn sessoes_permissoes_e_segregacao() -> Result<()> {
    let options = PgConnectOptions::from_str(&env::var("TEST_DATABASE_URL")?)?;
    ensure!(
        options.get_host() == "127.0.0.1" && options.get_database() == Some("inter_pj_test"),
        "Use um PostgreSQL descartável em loopback com banco inter_pj_test"
    );
    let pool = PgPoolOptions::new().connect_with(options).await?;
    Migrator::new(std::path::Path::new("migrations"))
        .await?
        .run(&pool)
        .await?;
    let tenant = Uuid::new_v4();
    let user = Uuid::new_v4();
    let pw = Uuid::new_v4().to_string();
    let email = format!("{user}@local.test");
    let other = Uuid::new_v4();
    let actor = Uuid::new_v4();
    for (company, person, mail) in [
        (tenant, user, email.clone()),
        (other, actor, format!("{actor}@local.test")),
    ] {
        query("INSERT INTO companies VALUES ($1,'Teste isolado')")
            .bind(company)
            .execute(&pool)
            .await?;
        query("INSERT INTO users(id,company_id,email,password_hash) VALUES($1,$2,$3,$4)")
            .bind(person)
            .bind(company)
            .bind(mail)
            .bind(hash(&pw)?)
            .execute(&pool)
            .await?;
        query("INSERT INTO user_roles VALUES ($1,'VIEWER')")
            .bind(person)
            .execute(&pool)
            .await?;
    }
    let marker = Uuid::new_v4().to_string();
    query("INSERT INTO audit_logs(company_id,actor,action) VALUES($1,$2,$3)")
        .bind(other)
        .bind(actor)
        .bind(&marker)
        .execute(&pool)
        .await?;
    let origin = "https://mock.local.test";
    let api = router(App {
        db: pool.clone(),
        secure: true,
        origin: origin.into(),
        dummy: Arc::new(hash(&pw)?),
        workers: Arc::new(Semaphore::new(4)),
        bank: Arc::new(MockBank(pool.clone())),
        mfa_key: Arc::new([0; 32]),
    });
    let creds = json!({"email":email,"password":pw});
    assert_eq!(
        chamada(&api, "/api/dashboard", "", None, origin)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        chamada(
            &api,
            "/api/login",
            "",
            Some(creds.clone()),
            "https://outra.invalid"
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    let login = chamada(&api, "/api/login", "", Some(creds.clone()), origin).await;
    assert_eq!(login.status(), StatusCode::OK);
    let raw = login.headers()[header::SET_COOKIE].to_str()?;
    for flag in ["HttpOnly", "Secure", "SameSite=Strict"] {
        assert!(raw.contains(flag));
    }
    let cookie = raw.split(';').next().unwrap();
    assert_eq!(
        chamada(&api, "/api/dashboard", cookie, None, origin)
            .await
            .status(),
        StatusCode::OK
    );
    exercitar_seguranca_folha(&api, &pool, cookie, origin, user, other, actor).await?;
    query("INSERT INTO mock_financial_items(id,company_id,creator_id,kind,party_name,description,amount_cents,due_on) VALUES($1,$2,$3,'PAGAR',' =1+1','Teste',100,'2026-11-25')")
        .bind(Uuid::new_v4()).bind(tenant).bind(user).execute(&pool).await?;
    let report = "/api/mock/financeiro/relatorio.csv?inicio=2026-11-01&fim=2026-11-30";
    let response = chamada(&api, report, cookie, None, origin).await;
    assert_eq!(response.status(), StatusCode::OK);
    let csv = String::from_utf8(to_bytes(response.into_body(), 65536).await?.to_vec())?;
    assert!(csv.contains("\"' =1+1\""));
    query("INSERT INTO mock_financial_items(id,company_id,creator_id,kind,party_name,description,amount_cents,due_on) SELECT gen_random_uuid(),$1,$2,'PAGAR','Teste','Limite CSV',100,'2026-11-25' FROM generate_series(1,10000)")
        .bind(tenant).bind(user).execute(&pool).await?;
    assert_eq!(
        chamada(&api, report, cookie, None, origin).await.status(),
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(
        chamada(&api, "/api/auditoria", cookie, None, origin)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    exercitar_emissao_mock(&api, &pool, cookie, origin, tenant, user, other).await?;
    let pix = "/api/pix/cobrancas/consultar";
    let demo = json!({"txid":"DEMO000000000000000000000001"});
    for (cred, payload, source, expected) in [
        ("", demo.clone(), origin, StatusCode::UNAUTHORIZED),
        (
            cookie,
            demo.clone(),
            "https://outra.invalid",
            StatusCode::FORBIDDEN,
        ),
        (
            cookie,
            json!({"txid":"curto"}),
            origin,
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (cookie, demo.clone(), origin, StatusCode::OK),
    ] {
        assert_eq!(
            chamada(&api, pix, cred, Some(payload), source)
                .await
                .status(),
            expected
        );
    }
    let audited: i64 = query_scalar("SELECT count(*) FROM audit_logs WHERE company_id=$1 AND actor=$2 AND action='Cobrança Pix consultada em MOCK'")
        .bind(tenant).bind(user).fetch_one(&pool).await?;
    assert_eq!(audited, 1);
    query("UPDATE user_roles SET role='AUDITOR' WHERE user_id=$1 AND role='VIEWER'")
        .bind(user)
        .execute(&pool)
        .await?;
    assert_eq!(
        chamada(&api, pix, cookie, Some(demo), origin)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    query("UPDATE user_roles SET role='VIEWER' WHERE user_id=$1 AND role='AUDITOR'")
        .bind(user)
        .execute(&pool)
        .await?;
    query("INSERT INTO user_roles VALUES ($1,'AUDITOR')")
        .bind(user)
        .execute(&pool)
        .await?;
    let audit = chamada(&api, "/api/auditoria", cookie, None, origin).await;
    assert_eq!(audit.status(), StatusCode::OK);
    let events = String::from_utf8(to_bytes(audit.into_body(), 65536).await?.to_vec())?;
    assert!(events.contains("Sessão iniciada") && !events.contains(&marker));
    assert_eq!(
        chamada(&api, "/api/logout", cookie, Some(json!({})), origin)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        chamada(&api, "/api/session", cookie, None, origin)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let again = chamada(&api, "/api/login", "", Some(creds.clone()), origin).await;
    assert_eq!(again.status(), StatusCode::OK);
    let active = again.headers()[header::SET_COOKIE]
        .to_str()?
        .split(';')
        .next()
        .unwrap();
    query("UPDATE user_sessions SET expires_at=now()-interval '1 second' WHERE user_id=$1")
        .bind(user)
        .execute(&pool)
        .await?;
    assert_eq!(
        chamada(&api, "/api/session", active, None, origin)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let invalid = json!({"email":email,"password":""});
    let (first, second) = tokio::join!(
        chamada(&api, "/api/login", "", Some(invalid.clone()), origin),
        chamada(&api, "/api/login", "", Some(invalid), origin)
    );
    assert_eq!(first.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(second.status(), StatusCode::UNAUTHORIZED);
    for _ in 0..3 {
        assert_eq!(
            chamada(
                &api,
                "/api/login",
                "",
                Some(json!({"email":email,"password":""})),
                origin
            )
            .await
            .status(),
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        chamada(&api, "/api/login", "", Some(creds), origin)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    Ok(())
}

async fn exercitar_seguranca_folha(
    api: &Router,
    pool: &sqlx_postgres::PgPool,
    cookie: &str,
    origin: &str,
    user: Uuid,
    other: Uuid,
    actor: Uuid,
) -> Result<()> {
    let (company,): (Uuid,) = query_as("SELECT company_id FROM users WHERE id=$1")
        .bind(user)
        .fetch_one(pool)
        .await?;
    query("INSERT INTO receipt_employees(id,company_id,name,active) VALUES($1,$2,'Pessoa sintética',true),($3,$2,'Pessoa inativa',false),($4,$5,'Pessoa de outra empresa',true)")
        .bind(Uuid::new_v4()).bind(company).bind(Uuid::new_v4()).bind(Uuid::new_v4()).bind(other).execute(pool).await?;
    assert_eq!(
        chamada(api, "/api/recibos/funcionarios", cookie, None, origin)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let employee = Uuid::new_v4();
    query("INSERT INTO mock_payroll_employees(id,company_id,creator_id,idempotency_key,name,original_name,salary_cents) VALUES($1,$2,$3,$4,'Funcionário de outra empresa','Funcionário de outra empresa',300000)")
        .bind(employee).bind(other).bind(actor).bind(Uuid::new_v4()).execute(pool).await?;
    let entries = format!("/api/mock/folha/lancamentos?funcionario_id={employee}");
    let entry = json!({"funcionario_id":employee,"tipo":"FALTA_INJUSTIFICADA","data":"2026-11-20","valor_centavos":null,"idempotencia":Uuid::new_v4()});
    let foreign_entry = Uuid::new_v4();
    query("INSERT INTO mock_payroll_entries(id,company_id,employee_id,creator_id,idempotency_key,kind,occurred_on) VALUES($1,$2,$3,$4,$5,'FALTA_INJUSTIFICADA','2026-11-20')")
        .bind(foreign_entry).bind(other).bind(employee).bind(actor).bind(Uuid::new_v4()).execute(pool).await?;
    let foreign_cancel = format!("/api/mock/folha/lancamentos/{foreign_entry}/cancelar");
    let foreign_preview =
        format!("/api/mock/folha/previa?funcionario_id={employee}&pagamento=2026-11-20");
    let cancel_input = json!({"idempotencia":Uuid::new_v4()});
    let employee_input = json!({"nome":"Funcionário fictício","salario_centavos":"300000","idempotencia":Uuid::new_v4()});
    for (path, body) in [
        ("/api/mock/folha/funcionarios", None),
        ("/api/mock/folha/funcionarios", Some(employee_input)),
        (entries.as_str(), None),
        (foreign_preview.as_str(), None),
        ("/api/mock/folha/relatorio?pagamento=2026-11-20", None),
        (
            "/api/mock/folha/fechamentos/lote",
            Some(
                json!({"pagamento":"2026-11-20","idempotencia":Uuid::new_v4(),"revisao":"0".repeat(64)}),
            ),
        ),
        (
            "/api/mock/folha/pagamentos/preparar-lote",
            Some(json!({"pagamento":"2026-11-20","idempotencia":Uuid::new_v4()})),
        ),
        (
            "/api/mock/folha/funcionarios/00000000-0000-0000-0000-000000000000/editar",
            Some(json!({"nome_anterior":"A","nome":"B","idempotencia":Uuid::new_v4()})),
        ),
        (
            "/api/mock/folha/fechamentos?funcionario_id=00000000-0000-0000-0000-000000000000&pagamento=2026-11-20",
            None,
        ),
        (
            "/api/mock/folha/pagamentos?funcionario_id=00000000-0000-0000-0000-000000000000&pagamento=2026-11-20",
            None,
        ),
        (
            "/api/mock/folha/pagamentos",
            Some(
                json!({"funcionario_id":employee,"pagamento":"2026-11-20","idempotencia":Uuid::new_v4()}),
            ),
        ),
        ("/api/mock/folha/lancamentos", Some(entry.clone())),
        (foreign_cancel.as_str(), Some(cancel_input.clone())),
        (
            "/api/mock/folha/salarios",
            Some(
                json!({"funcionario_id":employee,"vigente_a_partir":"2099-01-05","salario_centavos":"350000","idempotencia":Uuid::new_v4()}),
            ),
        ),
    ] {
        assert_eq!(
            chamada(api, path, cookie, body, origin).await.status(),
            StatusCode::FORBIDDEN
        );
    }
    query("INSERT INTO user_roles VALUES ($1,'ADMIN')")
        .bind(user)
        .execute(pool)
        .await?;
    let receipts = chamada(api, "/api/recibos/funcionarios", cookie, None, origin).await;
    assert_eq!(receipts.status(), StatusCode::OK);
    let receipts: Value = serde_json::from_slice(&to_bytes(receipts.into_body(), 65536).await?)?;
    assert_eq!(receipts.as_array().unwrap().len(), 1);
    assert_eq!(receipts[0]["nome"], "Pessoa sintética");
    let test_account = Uuid::new_v4();
    query("INSERT INTO bank_accounts(id,company_id,label) VALUES($1,$2,'Conta sintética')")
        .bind(test_account)
        .bind(company)
        .execute(pool)
        .await?;
    query("INSERT INTO bank_transactions(id,company_id,account_id,provider_reference,amount_cents,posted_at,inter_kind,inter_title,inter_description) VALUES($1,$2,$3,$4,-100,now(),'PIX','Pix enviado ','Pessoa sintética completa')")
        .bind(Uuid::new_v4()).bind(company).bind(test_account).bind(Uuid::new_v4().to_string()).execute(pool).await?;
    let suggestions = chamada(
        api,
        "/api/recibos/funcionarios/sugestoes",
        cookie,
        None,
        origin,
    )
    .await;
    assert_eq!(suggestions.status(), StatusCode::OK);
    let suggestions: Value =
        serde_json::from_slice(&to_bytes(suggestions.into_body(), 65536).await?)?;
    assert_eq!(suggestions.as_array().unwrap().len(), 1);
    assert_eq!(suggestions[0]["nome_sugerido"], "Pessoa sintética completa");
    let response = chamada(api, "/api/mock/folha/funcionarios", cookie, None, origin).await;
    assert_eq!(response.status(), StatusCode::OK);
    let visible: Value = serde_json::from_slice(&to_bytes(response.into_body(), 65536).await?)?;
    assert_eq!(visible, json!([]));
    assert_eq!(
        chamada(api, &foreign_cancel, cookie, Some(cancel_input), origin)
            .await
            .status(),
        StatusCode::NOT_FOUND
    );
    let response = chamada(api, &entries, cookie, None, origin).await;
    assert_eq!(response.status(), StatusCode::OK);
    let visible: Value = serde_json::from_slice(&to_bytes(response.into_body(), 65536).await?)?;
    assert_eq!(visible, json!([]));
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(entry),
            origin
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    let count: i64 = query_scalar("SELECT count(*) FROM mock_payroll_entries WHERE employee_id=$1")
        .bind(employee)
        .fetch_one(pool)
        .await?;
    assert_eq!(count, 1);
    let cancelled: bool =
        query_scalar("SELECT cancelled_at IS NOT NULL FROM mock_payroll_entries WHERE id=$1")
            .bind(foreign_entry)
            .fetch_one(pool)
            .await?;
    assert!(!cancelled);
    assert_eq!(chamada(api, "/api/mock/folha/salarios", cookie, Some(json!({"funcionario_id":employee,"vigente_a_partir":"2099-01-05","salario_centavos":"350000","idempotencia":Uuid::new_v4()})), origin).await.status(), StatusCode::NOT_FOUND);
    let own = Uuid::new_v4();
    query("INSERT INTO mock_payroll_employees(id,company_id,creator_id,idempotency_key,name,original_name,salary_cents) SELECT $1,company_id,id,$2,'Funcionário fictício','Funcionário fictício',300000 FROM users WHERE id=$3")
        .bind(own).bind(Uuid::new_v4()).bind(user).execute(pool).await?;
    let salary_key = Uuid::new_v4();
    let salary = json!({"funcionario_id":own,"vigente_a_partir":"2099-01-05","salario_centavos":"350000","idempotencia":salary_key});
    let (first, second) = tokio::join!(
        chamada(
            api,
            "/api/mock/folha/salarios",
            cookie,
            Some(salary.clone()),
            origin
        ),
        chamada(
            api,
            "/api/mock/folha/salarios",
            cookie,
            Some(salary.clone()),
            origin
        ),
    );
    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(second.status(), StatusCode::CREATED);
    assert_eq!(chamada(api, "/api/mock/folha/salarios", cookie, Some(json!({"funcionario_id":own,"vigente_a_partir":"2099-01-05","salario_centavos":"400000","idempotencia":Uuid::new_v4()})), origin).await.status(), StatusCode::CONFLICT);
    assert_eq!(chamada(api, "/api/mock/folha/salarios", cookie, Some(json!({"funcionario_id":own,"vigente_a_partir":"2000-01-05","salario_centavos":"400000","idempotencia":Uuid::new_v4()})), origin).await.status(), StatusCode::CONFLICT);
    let response = chamada(
        api,
        &format!("/api/mock/folha/salarios?funcionario_id={own}"),
        cookie,
        None,
        origin,
    )
    .await;
    let rows: Value = serde_json::from_slice(&to_bytes(response.into_body(), 65536).await?)?;
    assert_eq!(rows.as_array().unwrap().len(), 1);
    assert_eq!(rows[0]["salario_centavos"], "350000");
    let report = chamada(
        api,
        "/api/mock/folha/relatorio?pagamento=2099-01-05",
        cookie,
        None,
        origin,
    )
    .await;
    assert_eq!(report.status(), StatusCode::OK);
    let report: Value = serde_json::from_slice(&to_bytes(report.into_body(), 65536).await?)?;
    assert_eq!(report[0]["total_centavos"], "175000");
    let entry_key = Uuid::new_v4();
    let payload = json!({"funcionario_id":own,"tipo":"FALTA_INJUSTIFICADA","data":"2026-11-20","valor_centavos":null,"idempotencia":entry_key});
    let created = chamada(
        api,
        "/api/mock/folha/lancamentos",
        cookie,
        Some(payload.clone()),
        origin,
    )
    .await;
    assert_eq!(created.status(), StatusCode::CREATED);
    let preview = chamada(
        api,
        &format!("/api/mock/folha/previa?funcionario_id={own}&pagamento=2026-11-20"),
        cookie,
        None,
        origin,
    )
    .await;
    assert_eq!(preview.status(), StatusCode::OK);
    let preview: Value = serde_json::from_slice(&to_bytes(preview.into_body(), 65536).await?)?;
    assert_eq!(preview["base"], "150000");
    assert_eq!(preview["faltas"], "10000");
    assert_eq!(preview["total"], "140000");
    let report = chamada(
        api,
        "/api/mock/folha/relatorio?pagamento=2026-11-20",
        cookie,
        None,
        origin,
    )
    .await;
    assert_eq!(report.status(), StatusCode::OK);
    let report: Value = serde_json::from_slice(&to_bytes(report.into_body(), 65536).await?)?;
    assert_eq!(report.as_array().unwrap().len(), 1);
    assert_eq!(report[0]["funcionario_id"], own.to_string());
    assert_eq!(report[0]["faltas_injustificadas"], 1);
    assert_eq!(report[0]["desconto_faltas_centavos"], "10000");
    assert_eq!(report[0]["total_centavos"], "140000");
    assert_eq!(report[0]["situacao"], "PREVIA");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/relatorio?pagamento=2026-11-21",
            cookie,
            None,
            origin
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    for (kind, date, amount) in [
        ("PRODUCAO", "2026-11-21", "501"),
        ("ADIANTAMENTO", "2026-12-05", "101"),
        ("PRODUCAO", "2026-12-06", "900"),
    ] {
        let payload = json!({"funcionario_id":own,"tipo":kind,"data":date,"valor_centavos":amount,"idempotencia":Uuid::new_v4()});
        assert_eq!(
            chamada(
                api,
                "/api/mock/folha/lancamentos",
                cookie,
                Some(payload),
                origin
            )
            .await
            .status(),
            StatusCode::CREATED
        );
    }
    let preview = chamada(
        api,
        &format!("/api/mock/folha/previa?funcionario_id={own}&pagamento=2026-12-05"),
        cookie,
        None,
        origin,
    )
    .await;
    assert_eq!(preview.status(), StatusCode::OK);
    let preview: Value = serde_json::from_slice(&to_bytes(preview.into_body(), 65536).await?)?;
    assert_eq!(preview["producao"], "501");
    assert_eq!(preview["adiantamentos"], "101");
    assert_eq!(preview["faltas"], "0");
    assert_eq!(preview["total"], "150400");
    let justified = json!({"funcionario_id":own,"tipo":"FALTA_JUSTIFICADA","data":"2026-12-04","valor_centavos":null,"idempotencia":Uuid::new_v4()});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(justified),
            origin
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let report = chamada(
        api,
        "/api/mock/folha/relatorio?pagamento=2026-12-05",
        cookie,
        None,
        origin,
    )
    .await;
    assert_eq!(report.status(), StatusCode::OK);
    let report: Value = serde_json::from_slice(&to_bytes(report.into_body(), 65536).await?)?;
    assert_eq!(report[0]["faltas_justificadas"], 1);
    assert_eq!(report[0]["total_centavos"], "150400");
    assert_eq!(
        chamada(
            api,
            &format!("/api/mock/folha/previa?funcionario_id={employee}&pagamento=2026-11-20"),
            cookie,
            None,
            origin
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        chamada(
            api,
            &format!("/api/mock/folha/previa?funcionario_id={own}&pagamento=2026-11-21"),
            cookie,
            None,
            origin
        )
        .await
        .status(),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let created: Value = serde_json::from_slice(&to_bytes(created.into_body(), 65536).await?)?;
    let entry_id = created["id"].as_str().unwrap();
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(payload.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let duplicate = json!({"funcionario_id":own,"tipo":"FALTA_JUSTIFICADA","data":"2026-11-20","valor_centavos":null,"idempotencia":Uuid::new_v4()});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(duplicate.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let cancel_key = Uuid::new_v4();
    let cancel = format!("/api/mock/folha/lancamentos/{entry_id}/cancelar");
    let cancellation = json!({"idempotencia":cancel_key});
    let (first, second) = tokio::join!(
        chamada(api, &cancel, cookie, Some(cancellation.clone()), origin),
        chamada(api, &cancel, cookie, Some(cancellation.clone()), origin),
    );
    assert_eq!(first.status(), StatusCode::NO_CONTENT);
    assert_eq!(second.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        chamada(
            api,
            &cancel,
            cookie,
            Some(json!({"idempotencia":Uuid::new_v4()})),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(payload),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(duplicate),
            origin
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let rows = chamada(
        api,
        &format!("/api/mock/folha/lancamentos?funcionario_id={own}"),
        cookie,
        None,
        origin,
    )
    .await;
    let rows: Value = serde_json::from_slice(&to_bytes(rows.into_body(), 65536).await?)?;
    assert_eq!(
        rows.as_array()
            .unwrap()
            .iter()
            .filter(|row| row["cancelado"] == true)
            .count(),
        1
    );
    let audited: i64 = query_scalar("SELECT count(*) FROM audit_logs WHERE actor=$1 AND action='Lançamento fictício de folha cancelado'")
        .bind(user).fetch_one(pool).await?;
    assert_eq!(audited, 1);
    let close =
        json!({"funcionario_id":own,"pagamento":"2026-12-05","idempotencia":Uuid::new_v4()});
    let (first, second) = tokio::join!(
        chamada(
            api,
            "/api/mock/folha/fechamentos",
            cookie,
            Some(close.clone()),
            origin
        ),
        chamada(
            api,
            "/api/mock/folha/fechamentos",
            cookie,
            Some(close.clone()),
            origin
        )
    );
    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(second.status(), StatusCode::CREATED);
    let saved = chamada(
        api,
        &format!("/api/mock/folha/fechamentos?funcionario_id={own}&pagamento=2026-12-05"),
        cookie,
        None,
        origin,
    )
    .await;
    assert_eq!(saved.status(), StatusCode::OK);
    let saved: Value = serde_json::from_slice(&to_bytes(saved.into_body(), 65536).await?)?;
    assert_eq!(saved["total"], "150400");
    let payment =
        json!({"funcionario_id":own,"pagamento":"2026-12-05","idempotencia":Uuid::new_v4()});
    let (first, second) = tokio::join!(
        chamada(
            api,
            "/api/mock/folha/pagamentos",
            cookie,
            Some(payment.clone()),
            origin
        ),
        chamada(
            api,
            "/api/mock/folha/pagamentos",
            cookie,
            Some(payment.clone()),
            origin
        )
    );
    assert_eq!(first.status(), StatusCode::CREATED);
    assert_eq!(second.status(), StatusCode::CREATED);
    let result: Value = serde_json::from_slice(&to_bytes(first.into_body(), 65536).await?)?;
    assert_eq!(result["valor_centavos"], "150400");
    assert_eq!(result["situacao"], "AGUARDANDO_APROVACAO");
    assert_eq!(result["envio_bancario"], false);
    assert_eq!(result["agendamento_bancario"], false);
    let duplicate_payment =
        json!({"funcionario_id":own,"pagamento":"2026-12-05","idempotencia":Uuid::new_v4()});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos",
            cookie,
            Some(duplicate_payment),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let approval_key = Uuid::new_v4();
    let mut approval = json!({"id":result["id"],"funcionario_id":own,"pagamento":"2026-12-05","valor_centavos":"150400","chave_idempotencia":approval_key,"codigo_mfa":"000000"});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/simular-liquidacao",
            cookie,
            Some(approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/agendar",
            cookie,
            Some(approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/aprovar",
            cookie,
            Some(approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let approver = Uuid::new_v4();
    let token = format!("{}{}", approver.simple(), Uuid::new_v4().simple());
    let email = format!("{approver}@example.invalid");
    query("INSERT INTO users(id,company_id,email,password_hash) SELECT $1,company_id,$2,'teste' FROM users WHERE id=$3").bind(approver).bind(&email).bind(user).execute(pool).await?;
    query("INSERT INTO user_roles VALUES($1,'ADMIN')")
        .bind(approver)
        .execute(pool)
        .await?;
    use sha2::{Digest, Sha256};
    let foreign_token = format!("{}{}", actor.simple(), Uuid::new_v4().simple());
    query("INSERT INTO user_roles VALUES($1,'ADMIN')")
        .bind(actor)
        .execute(pool)
        .await?;
    query("INSERT INTO user_sessions VALUES($1,$2,now()+interval '1 hour')")
        .bind(Sha256::digest(foreign_token.as_bytes()).to_vec())
        .bind(actor)
        .execute(pool)
        .await?;
    let foreign_cookie = format!("pj_session={foreign_token}");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/aprovar",
            &foreign_cookie,
            Some(approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos",
            &foreign_cookie,
            Some(payment.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    query("DELETE FROM user_roles WHERE user_id=$1 AND role='ADMIN'")
        .bind(actor)
        .execute(pool)
        .await?;
    query("INSERT INTO user_sessions VALUES($1,$2,now()+interval '1 hour')")
        .bind(Sha256::digest(token.as_bytes()).to_vec())
        .bind(approver)
        .execute(pool)
        .await?;
    let secret = [12u8; 20];
    let encrypted =
        crate::mfa::encrypt(&[0; 32], &secret).map_err(|_| anyhow::anyhow!("cifra MFA"))?;
    query("INSERT INTO user_mfa_credentials(company_id,user_id,encrypted_secret,enabled_at) SELECT company_id,id,$2,now() FROM users WHERE id=$1").bind(approver).bind(encrypted).execute(pool).await?;
    let generator = totp_rs::Builder::new()
        .with_secret(secret.to_vec())
        .with_account_name(email)
        .build()?;
    let approver_cookie = format!("pj_session={token}");
    approval["codigo_mfa"] = json!("invalido");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/aprovar",
            &approver_cookie,
            Some(approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    approval["codigo_mfa"] = json!(generator.generate_current().to_string());
    let approved = chamada(
        api,
        "/api/mock/folha/pagamentos/aprovar",
        &approver_cookie,
        Some(approval.clone()),
        origin,
    )
    .await;
    assert_eq!(approved.status(), StatusCode::OK);
    let approved: Value = serde_json::from_slice(&to_bytes(approved.into_body(), 65536).await?)?;
    assert_eq!(approved["situacao"], "APROVADO_MOCK");
    assert_eq!(approved["envio_bancario"], false);
    let creator_secret = [13u8; 20];
    let creator_cipher =
        crate::mfa::encrypt(&[0; 32], &creator_secret).map_err(|_| anyhow::anyhow!("cifra MFA"))?;
    query("INSERT INTO user_mfa_credentials(company_id,user_id,encrypted_secret,enabled_at) SELECT company_id,id,$2,now() FROM users WHERE id=$1").bind(user).bind(creator_cipher).execute(pool).await?;
    let creator_totp = totp_rs::Builder::new()
        .with_secret(creator_secret.to_vec())
        .with_account_name("ficticio@example.invalid".to_owned())
        .build()?;
    // Apenas o solicitante designado prepara alterações; o ADMIN designado aprova.
    let editor = Uuid::new_v4();
    let editor_token = format!("{}{}", editor.simple(), Uuid::new_v4().simple());
    let editor_secret = [14u8; 20];
    let editor_cipher =
        crate::mfa::encrypt(&[0; 32], &editor_secret).map_err(|_| anyhow::anyhow!("cifra MFA"))?;
    query("INSERT INTO users(id,company_id,email,password_hash) SELECT $1,company_id,$2,'teste' FROM users WHERE id=$3").bind(editor).bind(format!("{editor}@example.invalid")).bind(user).execute(pool).await?;
    query("INSERT INTO user_roles VALUES($1,'RECEIPT_EDITOR')")
        .bind(editor)
        .execute(pool)
        .await?;
    query("INSERT INTO user_sessions VALUES($1,$2,now()+interval '1 hour')")
        .bind(Sha256::digest(editor_token.as_bytes()).to_vec())
        .bind(editor)
        .execute(pool)
        .await?;
    query("INSERT INTO user_mfa_credentials(company_id,user_id,encrypted_secret,enabled_at) SELECT company_id,id,$2,now() FROM users WHERE id=$1").bind(editor).bind(editor_cipher).execute(pool).await?;
    query("INSERT INTO receipt_company_authority(company_id,requester_id,approver_id) VALUES($1,$2,$3)").bind(company).bind(editor).bind(approver).execute(pool).await?;
    let editor_cookie = format!("pj_session={editor_token}");
    let editor_totp = totp_rs::Builder::new()
        .with_secret(editor_secret.to_vec())
        .with_account_name("editor@example.invalid".to_owned())
        .build()?;
    let production_api = router(App {
        db: pool.clone(),
        secure: true,
        origin: origin.into(),
        dummy: Arc::new(hash("senha sintética de teste")?),
        workers: Arc::new(Semaphore::new(4)),
        bank: Arc::new(ReceiptProductionStub),
        mfa_key: Arc::new([0; 32]),
    });
    assert_eq!(
        chamada(&production_api, "/api/mfa", &editor_cookie, None, origin)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        chamada(&production_api, "/api/mfa", &approver_cookie, None, origin)
            .await
            .status(),
        StatusCode::OK
    );
    assert_eq!(
        chamada(&production_api, "/api/mfa", cookie, None, origin)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id IN ($1,$2)")
        .bind(editor)
        .bind(approver)
        .execute(pool)
        .await?;
    let request_key = Uuid::new_v4();
    let change = json!({"funcionario_id":receipts[0]["id"],"nome_anterior":"Pessoa sintética","nome":"Pessoa sintética completa","idempotencia":request_key,"codigo_mfa":editor_totp.generate_current().to_string()});
    let change_path = "/api/recibos/funcionarios/solicitacoes";
    assert_eq!(
        chamada(api, change_path, cookie, Some(change.clone()), origin)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(chamada(api, "/api/mock/pagamentos/pix", &editor_cookie, Some(json!({"intent_id":Uuid::new_v4(),"destinatario":"FORNECEDOR_DEMO","valor_centavos":"100"})), origin).await.status(), StatusCode::FORBIDDEN);
    query("INSERT INTO user_roles VALUES($1,'OPERATOR')")
        .bind(editor)
        .execute(pool)
        .await?;
    assert_eq!(
        chamada(
            api,
            "/api/recibos/funcionarios",
            &editor_cookie,
            None,
            origin
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    query("DELETE FROM user_roles WHERE user_id=$1 AND role='OPERATOR'")
        .bind(editor)
        .execute(pool)
        .await?;
    let request = chamada(
        api,
        change_path,
        &editor_cookie,
        Some(change.clone()),
        origin,
    )
    .await;
    assert_eq!(request.status(), StatusCode::OK);
    let requested: Value = serde_json::from_slice(&to_bytes(request.into_body(), 65536).await?)?;
    assert_eq!(
        chamada(
            api,
            change_path,
            &editor_cookie,
            Some(change.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::OK
    );
    let mut changed_payload = change.clone();
    changed_payload["nome"] = json!("Nome diferente");
    assert_eq!(
        chamada(
            api,
            change_path,
            &editor_cookie,
            Some(changed_payload),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let approve_path = format!(
        "{change_path}/{}/aprovar",
        requested["id"].as_str().unwrap()
    );
    let mut receipt_approval = json!({"idempotencia":Uuid::new_v4(),"codigo_mfa":generator.generate_current().to_string()});
    assert_eq!(
        chamada(
            api,
            &approve_path,
            cookie,
            Some(receipt_approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        chamada(
            api,
            &approve_path,
            &editor_cookie,
            Some(receipt_approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    query("INSERT INTO user_roles VALUES($1,'ADMIN')")
        .bind(actor)
        .execute(pool)
        .await?;
    assert_eq!(
        chamada(
            api,
            &approve_path,
            &foreign_cookie,
            Some(receipt_approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    query("DELETE FROM user_roles WHERE user_id=$1 AND role='ADMIN'")
        .bind(actor)
        .execute(pool)
        .await?;
    receipt_approval["codigo_mfa"] = json!("invalido");
    assert_eq!(
        chamada(
            api,
            &approve_path,
            &approver_cookie,
            Some(receipt_approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    receipt_approval["codigo_mfa"] = json!(generator.generate_current().to_string());
    assert_eq!(
        chamada(
            api,
            &approve_path,
            &approver_cookie,
            Some(receipt_approval.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::OK
    );
    assert_eq!(
        chamada(
            api,
            &approve_path,
            &approver_cookie,
            Some(receipt_approval),
            origin
        )
        .await
        .status(),
        StatusCode::OK
    );
    let names = chamada(api, "/api/recibos/funcionarios", cookie, None, origin).await;
    let names: Value = serde_json::from_slice(&to_bytes(names.into_body(), 65536).await?)?;
    assert_eq!(names[0]["nome"], "Pessoa sintética completa");
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id IN ($1,$2)")
        .bind(editor)
        .bind(approver)
        .execute(pool)
        .await?;
    let create = json!({"funcionario_id":null,"nome_anterior":null,"nome":"Outra pessoa sintética","idempotencia":Uuid::new_v4(),"codigo_mfa":editor_totp.generate_current().to_string()});
    let created = chamada(
        api,
        change_path,
        &editor_cookie,
        Some(create.clone()),
        origin,
    )
    .await;
    assert_eq!(created.status(), StatusCode::OK);
    let created: Value = serde_json::from_slice(&to_bytes(created.into_body(), 65536).await?)?;
    assert_eq!(
        chamada(api, change_path, &editor_cookie, Some(create), origin)
            .await
            .status(),
        StatusCode::OK
    );
    let create_approval = json!({"idempotencia":Uuid::new_v4(),"codigo_mfa":generator.generate_current().to_string()});
    let create_path = format!("{change_path}/{}/aprovar", created["id"].as_str().unwrap());
    assert_eq!(
        chamada(
            api,
            &create_path,
            &approver_cookie,
            Some(create_approval),
            origin
        )
        .await
        .status(),
        StatusCode::OK
    );
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id IN ($1,$2)")
        .bind(editor)
        .bind(approver)
        .execute(pool)
        .await?;
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(user)
        .execute(pool)
        .await?;
    let schedule = json!({"id":result["id"],"funcionario_id":own,"pagamento":"2026-12-05","valor_centavos":"150400","chave_idempotencia":Uuid::new_v4(),"codigo_mfa":creator_totp.generate_current().to_string()});
    let scheduled = chamada(
        api,
        "/api/mock/folha/pagamentos/agendar",
        cookie,
        Some(schedule.clone()),
        origin,
    )
    .await;
    assert_eq!(scheduled.status(), StatusCode::OK);
    let scheduled: Value = serde_json::from_slice(&to_bytes(scheduled.into_body(), 65536).await?)?;
    assert_eq!(scheduled["situacao"], "AGENDADO_MOCK");
    assert_eq!(scheduled["agendamento_bancario"], false);
    let simulator = Uuid::new_v4();
    let sim_token = format!("{}{}", simulator.simple(), Uuid::new_v4().simple());
    let sim_email = format!("{simulator}@example.invalid");
    query("INSERT INTO users(id,company_id,email,password_hash) SELECT $1,company_id,$2,'teste' FROM users WHERE id=$3").bind(simulator).bind(&sim_email).bind(user).execute(pool).await?;
    query("INSERT INTO user_roles VALUES($1,'ADMIN')")
        .bind(simulator)
        .execute(pool)
        .await?;
    query("INSERT INTO user_sessions VALUES($1,$2,now()+interval '1 hour')")
        .bind(Sha256::digest(sim_token.as_bytes()).to_vec())
        .bind(simulator)
        .execute(pool)
        .await?;
    let sim_secret = [14u8; 20];
    let sim_cipher =
        crate::mfa::encrypt(&[0; 32], &sim_secret).map_err(|_| anyhow::anyhow!("cifra MFA"))?;
    query("INSERT INTO user_mfa_credentials(company_id,user_id,encrypted_secret,enabled_at) SELECT company_id,id,$2,now() FROM users WHERE id=$1").bind(simulator).bind(sim_cipher).execute(pool).await?;
    let sim_totp = totp_rs::Builder::new()
        .with_secret(sim_secret.to_vec())
        .with_account_name(sim_email)
        .build()?;
    let sim_cookie = format!("pj_session={sim_token}");
    let settlement = json!({"id":result["id"],"funcionario_id":own,"pagamento":"2026-12-05","valor_centavos":"150400","chave_idempotencia":Uuid::new_v4(),"codigo_mfa":sim_totp.generate_current().to_string()});
    let mut invalid_settlement = settlement.clone();
    invalid_settlement["codigo_mfa"] = json!("invalido");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/simular-liquidacao",
            &sim_cookie,
            Some(invalid_settlement),
            origin
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let settled = chamada(
        api,
        "/api/mock/folha/pagamentos/simular-liquidacao",
        &sim_cookie,
        Some(settlement.clone()),
        origin,
    )
    .await;
    assert_eq!(settled.status(), StatusCode::OK);
    let settled: Value = serde_json::from_slice(&to_bytes(settled.into_body(), 65536).await?)?;
    assert_eq!(settled["situacao"], "LIQUIDADO_MOCK");
    assert_eq!(settled["envio_bancario"], false);
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/simular-liquidacao",
            &sim_cookie,
            Some(settlement),
            origin
        )
        .await
        .status(),
        StatusCode::OK
    );
    for (path, actor_cookie, body) in [
        ("/api/mock/folha/pagamentos/agendar", cookie, schedule),
        (
            "/api/mock/folha/pagamentos/aprovar",
            approver_cookie.as_str(),
            approval,
        ),
    ] {
        let response = chamada(api, path, actor_cookie, Some(body), origin).await;
        assert_eq!(response.status(), StatusCode::OK);
        let result: Value = serde_json::from_slice(&to_bytes(response.into_body(), 65536).await?)?;
        assert_eq!(result["situacao"], "LIQUIDADO_MOCK");
    }
    let locked_entry: Uuid = query_scalar("SELECT id FROM mock_payroll_entries WHERE company_id=(SELECT company_id FROM users WHERE id=$1) AND employee_id=$2 AND occurred_on='2026-12-05'")
        .bind(user).bind(own).fetch_one(pool).await?;
    assert_eq!(
        chamada(
            api,
            &format!("/api/mock/folha/lancamentos/{locked_entry}/cancelar"),
            cookie,
            Some(json!({"idempotencia":Uuid::new_v4()})),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let race_close =
        json!({"funcionario_id":own,"pagamento":"2026-12-20","idempotencia":Uuid::new_v4()});
    let race_entry = json!({"funcionario_id":own,"tipo":"PRODUCAO","data":"2026-12-20","valor_centavos":"10","idempotencia":Uuid::new_v4()});
    let (closed, entry) = tokio::join!(
        chamada(
            api,
            "/api/mock/folha/fechamentos",
            cookie,
            Some(race_close),
            origin
        ),
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(race_entry),
            origin
        )
    );
    assert_eq!(closed.status(), StatusCode::CREATED);
    let entry_status = entry.status();
    assert!(matches!(
        entry_status,
        StatusCode::CREATED | StatusCode::CONFLICT
    ));
    let snapshot: Value = serde_json::from_slice(&to_bytes(closed.into_body(), 65536).await?)?;
    assert_eq!(
        snapshot["producao"],
        if entry_status == StatusCode::CREATED {
            "910"
        } else {
            "900"
        }
    );
    let late = json!({"funcionario_id":own,"tipo":"PRODUCAO","data":"2026-12-05","valor_centavos":"10","idempotencia":Uuid::new_v4()});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(late),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let again =
        json!({"funcionario_id":own,"pagamento":"2026-12-05","idempotencia":Uuid::new_v4()});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/fechamentos",
            cookie,
            Some(again),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let report = chamada(
        api,
        "/api/mock/folha/relatorio?pagamento=2026-12-05",
        cookie,
        None,
        origin,
    )
    .await;
    let report: Value = serde_json::from_slice(&to_bytes(report.into_body(), 65536).await?)?;
    assert_eq!(report[0]["situacao"], "LIQUIDADO_MOCK");
    assert_eq!(report[0]["total_centavos"], "150400");
    let create_input =
        json!({"nome":"Nome original","salario_centavos":"300000","idempotencia":Uuid::new_v4()});
    let employee_response = chamada(
        api,
        "/api/mock/folha/funcionarios",
        cookie,
        Some(create_input.clone()),
        origin,
    )
    .await;
    assert_eq!(employee_response.status(), StatusCode::CREATED);
    let created_employee: Value =
        serde_json::from_slice(&to_bytes(employee_response.into_body(), 65536).await?)?;
    let edit_path = format!(
        "/api/mock/folha/funcionarios/{}/editar",
        created_employee["id"].as_str().unwrap()
    );
    let edit_input = json!({"nome_anterior":"Nome original","nome":"Nome corrigido","idempotencia":Uuid::new_v4()});
    let (first, second) = tokio::join!(
        chamada(api, &edit_path, cookie, Some(edit_input.clone()), origin),
        chamada(api, &edit_path, cookie, Some(edit_input.clone()), origin)
    );
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let repeat = chamada(
        api,
        "/api/mock/folha/funcionarios",
        cookie,
        Some(create_input),
        origin,
    )
    .await;
    assert_eq!(repeat.status(), StatusCode::CREATED);
    let repeat: Value = serde_json::from_slice(&to_bytes(repeat.into_body(), 65536).await?)?;
    assert_eq!(repeat["nome"], "Nome corrigido");
    let conflict =
        json!({"nome_anterior":"Nome original","nome":"Outro nome","idempotencia":Uuid::new_v4()});
    assert_eq!(
        chamada(api, &edit_path, cookie, Some(conflict), origin)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        chamada(
            api,
            &format!("/api/mock/folha/funcionarios/{employee}/editar"),
            cookie,
            Some(edit_input),
            origin
        )
        .await
        .status(),
        StatusCode::NOT_FOUND
    );
    let bulk = json!({"pagamento":"2026-12-20","idempotencia":Uuid::new_v4()});
    let (first, second) = tokio::join!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/preparar-lote",
            cookie,
            Some(bulk.clone()),
            origin
        ),
        chamada(
            api,
            "/api/mock/folha/pagamentos/preparar-lote",
            cookie,
            Some(bulk.clone()),
            origin
        )
    );
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let first: Value = serde_json::from_slice(&to_bytes(first.into_body(), 65536).await?)?;
    let second: Value = serde_json::from_slice(&to_bytes(second.into_body(), 65536).await?)?;
    assert_eq!(first, json!({"criados":1,"ignorados":1}));
    assert_eq!(first, second);
    let bulk_conflict = json!({"pagamento":"2026-12-05","idempotencia":bulk["idempotencia"]});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/pagamentos/preparar-lote",
            cookie,
            Some(bulk_conflict),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let again = json!({"pagamento":"2026-12-20","idempotencia":Uuid::new_v4()});
    let again = chamada(
        api,
        "/api/mock/folha/pagamentos/preparar-lote",
        cookie,
        Some(again),
        origin,
    )
    .await;
    assert_eq!(again.status(), StatusCode::OK);
    let again: Value = serde_json::from_slice(&to_bytes(again.into_body(), 65536).await?)?;
    assert_eq!(again, json!({"criados":0,"ignorados":2}));
    let report = chamada(
        api,
        "/api/mock/folha/relatorio?pagamento=2026-12-20",
        cookie,
        None,
        origin,
    )
    .await;
    let report_bytes = to_bytes(report.into_body(), 65536).await?;
    let old_hash = hex::encode(Sha256::digest(&report_bytes));
    let batch_key = Uuid::new_v4();
    let other_employee = created_employee["id"].as_str().unwrap();
    let extra = json!({"funcionario_id":other_employee,"tipo":"PRODUCAO","data":"2026-12-20","valor_centavos":"11","idempotencia":Uuid::new_v4()});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/lancamentos",
            cookie,
            Some(extra),
            origin
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let stale = json!({"pagamento":"2026-12-20","idempotencia":batch_key,"revisao":old_hash});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/fechamentos/lote",
            cookie,
            Some(stale),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let preview_path =
        format!("/api/mock/folha/previa?funcionario_id={other_employee}&pagamento=2026-12-20");
    let preview = chamada(api, &preview_path, cookie, None, origin).await;
    let preview_bytes = to_bytes(preview.into_body(), 65536).await?;
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(user)
        .execute(pool)
        .await?;
    let adjustment = json!({"funcionario_id":other_employee,"pagamento":"2026-12-20","valor_final_centavos":"155000","justificativa":"Correção fictícia","revisao":hex::encode(Sha256::digest(&preview_bytes)),"idempotencia":Uuid::new_v4(),"codigo_mfa":creator_totp.generate_current().to_string()});
    let mut invalid_mfa = adjustment.clone();
    invalid_mfa["codigo_mfa"] = json!("invalido");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/ajustes",
            cookie,
            Some(invalid_mfa),
            origin
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let first = chamada(
        api,
        "/api/mock/folha/ajustes",
        cookie,
        Some(adjustment.clone()),
        origin,
    )
    .await;
    assert_eq!(first.status(), StatusCode::OK);
    let first: Value = serde_json::from_slice(&to_bytes(first.into_body(), 65536).await?)?;
    assert_eq!(first["total"], "155000");
    assert_eq!(first["ajuste"], "4989");
    let repeated = chamada(
        api,
        "/api/mock/folha/ajustes",
        cookie,
        Some(adjustment.clone()),
        origin,
    )
    .await;
    assert_eq!(repeated.status(), StatusCode::OK);
    let repeated: Value = serde_json::from_slice(&to_bytes(repeated.into_body(), 65536).await?)?;
    assert_eq!(first, repeated);
    let mut conflicting = adjustment.clone();
    conflicting["valor_final_centavos"] = json!("155001");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/ajustes",
            cookie,
            Some(conflicting),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let report = chamada(
        api,
        "/api/mock/folha/relatorio?pagamento=2026-12-20",
        cookie,
        None,
        origin,
    )
    .await;
    let report_bytes = to_bytes(report.into_body(), 65536).await?;
    let hash = hex::encode(Sha256::digest(&report_bytes));
    let bulk_close = json!({"pagamento":"2026-12-20","idempotencia":batch_key,"revisao":hash});
    let (first, second) = tokio::join!(
        chamada(
            api,
            "/api/mock/folha/fechamentos/lote",
            cookie,
            Some(bulk_close.clone()),
            origin
        ),
        chamada(
            api,
            "/api/mock/folha/fechamentos/lote",
            cookie,
            Some(bulk_close.clone()),
            origin
        )
    );
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(second.status(), StatusCode::OK);
    let first: Value = serde_json::from_slice(&to_bytes(first.into_body(), 65536).await?)?;
    let second: Value = serde_json::from_slice(&to_bytes(second.into_body(), 65536).await?)?;
    assert_eq!(first, json!({"criados":1,"ignorados":1}));
    assert_eq!(first, second);
    let other_closure = chamada(
        api,
        &format!(
            "/api/mock/folha/fechamentos?funcionario_id={other_employee}&pagamento=2026-12-20"
        ),
        cookie,
        None,
        origin,
    )
    .await;
    let other_closure: Value =
        serde_json::from_slice(&to_bytes(other_closure.into_body(), 65536).await?)?;
    assert_eq!(other_closure["total"], "155000");
    assert_eq!(other_closure["ajuste"], "4989");
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(user)
        .execute(pool)
        .await?;
    let document = json!({"funcionario_id":other_employee,"tipo":"DECIMO_TERCEIRO","ano":2026,"parcela":1,"data":"2026-12-20","pagamento":null,"valor_centavos":"50000","descricao":"13º fictício","idempotencia":Uuid::new_v4(),"codigo_mfa":creator_totp.generate_current().to_string()});
    let mut invalid_document = document.clone();
    invalid_document["codigo_mfa"] = json!("invalido");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/documentos",
            cookie,
            Some(invalid_document),
            origin
        )
        .await
        .status(),
        StatusCode::UNAUTHORIZED
    );
    let created = chamada(
        api,
        "/api/mock/folha/documentos",
        cookie,
        Some(document.clone()),
        origin,
    )
    .await;
    assert_eq!(created.status(), StatusCode::OK);
    let created: Value = serde_json::from_slice(&to_bytes(created.into_body(), 65536).await?)?;
    assert_eq!(created["finalizado"], false);
    let repeated = chamada(
        api,
        "/api/mock/folha/documentos",
        cookie,
        Some(document.clone()),
        origin,
    )
    .await;
    assert_eq!(repeated.status(), StatusCode::OK);
    let repeated: Value = serde_json::from_slice(&to_bytes(repeated.into_body(), 65536).await?)?;
    assert_eq!(created, repeated);
    let mut conflict = document.clone();
    conflict["valor_centavos"] = json!("51000");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/documentos",
            cookie,
            Some(conflict),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let mut missing_closure = document.clone();
    missing_closure["tipo"] = json!("COMPLEMENTAR");
    missing_closure["ano"] = Value::Null;
    missing_closure["parcela"] = Value::Null;
    missing_closure["pagamento"] = json!("2027-01-05");
    missing_closure["idempotencia"] = json!(Uuid::new_v4());
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/documentos",
            cookie,
            Some(missing_closure),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    let id = created["id"].as_str().unwrap();
    let finish_path = format!("/api/mock/folha/documentos/{id}/finalizar");
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(approver)
        .execute(pool)
        .await?;
    let finish = json!({"idempotencia":Uuid::new_v4(),"codigo_mfa":generator.generate_current().to_string()});
    assert_eq!(
        chamada(api, &finish_path, cookie, Some(finish.clone()), origin)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    let result = chamada(
        api,
        &finish_path,
        &approver_cookie,
        Some(finish.clone()),
        origin,
    )
    .await;
    assert_eq!(result.status(), StatusCode::OK);
    let result: Value = serde_json::from_slice(&to_bytes(result.into_body(), 65536).await?)?;
    assert_eq!(result["finalizado"], true);
    assert_eq!(
        chamada(api, &finish_path, &approver_cookie, Some(finish), origin)
            .await
            .status(),
        StatusCode::OK
    );
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(user)
        .execute(pool)
        .await?;
    let complement = json!({"funcionario_id":other_employee,"tipo":"COMPLEMENTAR","ano":null,"parcela":null,"data":"2026-12-21","pagamento":"2026-12-20","valor_centavos":"-1000","descricao":"Diferença fictícia","idempotencia":Uuid::new_v4(),"codigo_mfa":creator_totp.generate_current().to_string()});
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/documentos",
            cookie,
            Some(complement),
            origin
        )
        .await
        .status(),
        StatusCode::OK
    );
    let unchanged = chamada(
        api,
        &format!(
            "/api/mock/folha/fechamentos?funcionario_id={other_employee}&pagamento=2026-12-20"
        ),
        cookie,
        None,
        origin,
    )
    .await;
    let unchanged: Value = serde_json::from_slice(&to_bytes(unchanged.into_body(), 65536).await?)?;
    assert_eq!(unchanged["total"], "155000");
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(user)
        .execute(pool)
        .await?;
    let mut draft = document.clone();
    draft["ano"] = json!(2027);
    draft["idempotencia"] = json!(Uuid::new_v4());
    let created = chamada(
        api,
        "/api/mock/folha/documentos",
        cookie,
        Some(draft.clone()),
        origin,
    )
    .await;
    assert_eq!(created.status(), StatusCode::OK);
    let created: Value = serde_json::from_slice(&to_bytes(created.into_body(), 65536).await?)?;
    let cancel_path = format!(
        "/api/mock/folha/documentos/{}/cancelar",
        created["id"].as_str().unwrap()
    );
    let cancel = json!({"motivo":"Correção fictícia","idempotencia":Uuid::new_v4(),"codigo_mfa":creator_totp.generate_current().to_string()});
    assert_eq!(
        chamada(
            api,
            &cancel_path,
            &approver_cookie,
            Some(cancel.clone()),
            origin
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(user)
        .execute(pool)
        .await?;
    let mut invalid_cancel = cancel.clone();
    invalid_cancel["codigo_mfa"] = json!("invalido");
    assert_eq!(
        chamada(api, &cancel_path, cookie, Some(invalid_cancel), origin)
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
    let cancelled = chamada(api, &cancel_path, cookie, Some(cancel.clone()), origin).await;
    assert_eq!(cancelled.status(), StatusCode::OK);
    let cancelled: Value = serde_json::from_slice(&to_bytes(cancelled.into_body(), 65536).await?)?;
    assert_eq!(cancelled["cancelado"], true);
    assert_eq!(
        chamada(api, &cancel_path, cookie, Some(cancel.clone()), origin)
            .await
            .status(),
        StatusCode::OK
    );
    let mut different_cancel = cancel;
    different_cancel["motivo"] = json!("Outro motivo");
    assert_eq!(
        chamada(api, &cancel_path, cookie, Some(different_cancel), origin)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let cancelled_id = created["id"].as_str().unwrap();
    let final_path = format!("/api/mock/folha/documentos/{cancelled_id}/finalizar");
    assert_eq!(
        chamada(
            api,
            &final_path,
            &approver_cookie,
            Some(json!({"idempotencia":Uuid::new_v4(),"codigo_mfa":"000000"})),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    query("UPDATE user_mfa_credentials SET last_totp_counter=-1 WHERE user_id=$1")
        .bind(user)
        .execute(pool)
        .await?;
    draft["idempotencia"] = json!(Uuid::new_v4());
    draft["valor_centavos"] = json!("51000");
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/documentos",
            cookie,
            Some(draft),
            origin
        )
        .await
        .status(),
        StatusCode::OK
    );
    let final_cancel = format!("/api/mock/folha/documentos/{id}/cancelar");
    assert_eq!(chamada(api, &final_cancel, cookie, Some(json!({"motivo":"Não permitido","idempotencia":Uuid::new_v4(),"codigo_mfa":"000000"})), origin).await.status(), StatusCode::CONFLICT);
    let mut after_closure = adjustment;
    after_closure["idempotencia"] = json!(Uuid::new_v4());
    assert_eq!(
        chamada(
            api,
            "/api/mock/folha/ajustes",
            cookie,
            Some(after_closure),
            origin
        )
        .await
        .status(),
        StatusCode::CONFLICT
    );
    query("DELETE FROM user_roles WHERE user_id=$1 AND role='ADMIN'")
        .bind(user)
        .execute(pool)
        .await?;
    Ok(())
}

async fn exercitar_emissao_mock(
    api: &Router,
    pool: &PgPool,
    cookie: &str,
    origin: &str,
    company: Uuid,
    actor: Uuid,
    other: Uuid,
) -> Result<()> {
    const ROUTE: &str = "/api/mock/pix/cobrancas";
    let id = Uuid::new_v4();
    let request = |cents: &str| json!({"intent_id":id,"original_cents":cents});
    assert_eq!(
        chamada(api, ROUTE, cookie, Some(request("4250")), origin)
            .await
            .status(),
        StatusCode::FORBIDDEN
    );
    query("INSERT INTO user_roles VALUES ($1, 'OPERATOR')")
        .bind(actor)
        .execute(pool)
        .await?;
    assert_eq!(
        chamada(
            api,
            ROUTE,
            cookie,
            Some(request("4250")),
            "https://outra.invalid"
        )
        .await
        .status(),
        StatusCode::FORBIDDEN
    );
    for invalid in ["0", "-10", "4.25", "9999999999999", "01", ""] {
        assert_eq!(
            chamada(api, ROUTE, cookie, Some(request(invalid)), origin)
                .await
                .status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
    let send = || chamada(api, ROUTE, cookie, Some(request("4250")), origin);
    let (first, second) = tokio::join!(send(), send());
    let mut statuses = [first.status(), second.status()];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::CREATED]);
    let body = to_bytes(first.into_body(), 8192).await?;
    assert_eq!(body, to_bytes(second.into_body(), 8192).await?);
    let charge: Value = serde_json::from_slice(&body)?;
    let txid = domain::pix::Txid::for_mock_intent(id);
    assert_eq!(charge["txid"], txid.as_str());
    assert_eq!(charge["source"], "MOCK");
    assert_eq!(charge["status"], "ATIVA");
    assert_eq!(charge["original_cents"], "4250");
    assert!(
        charge["mock_code"]["copy_paste"]
            .as_str()
            .unwrap()
            .contains("pix.invalid/")
    );
    assert_eq!(
        chamada(api, ROUTE, cookie, Some(request("4251")), origin)
            .await
            .status(),
        StatusCode::CONFLICT
    );
    let read = infrastructure::banking::mock_pix::find(
        pool,
        company,
        domain::pix::Txid::for_mock_intent(id),
    )
    .await?;
    assert_eq!(serde_json::to_value(read)?, charge);
    assert!(matches!(
        infrastructure::banking::mock_pix::find(
            pool,
            other,
            domain::pix::Txid::for_mock_intent(id),
        )
        .await,
        Err(infrastructure::banking::inter::BankError::PixNotFound)
    ));
    let n: i64 = query_scalar("SELECT count(*) FROM audit_logs WHERE company_id=$1 AND actor=$2 AND action='Cobrança Pix emitida em MOCK'")
        .bind(company).bind(actor).fetch_one(pool).await?;
    assert_eq!(n, 1);
    exercitar_recebimentos_mock(api, pool, cookie, origin, company, txid).await?;
    query("DELETE FROM user_roles WHERE user_id=$1 AND role='OPERATOR'")
        .bind(actor)
        .execute(pool)
        .await?;
    Ok(())
}

async fn exercitar_recebimentos_mock(
    api: &Router,
    pool: &PgPool,
    cookie: &str,
    origin: &str,
    company: Uuid,
    txid: domain::pix::Txid,
) -> Result<()> {
    let receive = || {
        chamada(
            api,
            "/api/mock/recebimentos/pix",
            cookie,
            Some(json!({"txid":txid.as_str()})),
            origin,
        )
    };
    let (first, second) = tokio::join!(receive(), receive());
    assert_eq!(first.status(), StatusCode::ACCEPTED);
    assert_eq!(second.status(), StatusCode::ACCEPTED);
    let first: Value = serde_json::from_slice(&to_bytes(first.into_body(), 8192).await?)?;
    let second: Value = serde_json::from_slice(&to_bytes(second.into_body(), 8192).await?)?;
    assert_eq!(first, second);
    let e2e = first["end_to_end_id"].as_str().unwrap();
    assert_eq!(e2e.len(), 32);
    query("UPDATE collection_events SET next_at='-infinity' WHERE company_id=$1 AND family='PIX' AND reference=$2 AND state='AGUARDANDO'")
        .bind(company).bind(e2e).execute(pool).await?;
    assert!(
        recebimentos::worker::process_one(&App {
            db: pool.clone(),
            secure: true,
            origin: origin.into(),
            dummy: Arc::new(String::new()),
            workers: Arc::new(Semaphore::new(1)),
            bank: Arc::new(MockBank(pool.clone())),
            mfa_key: Arc::new([0; 32]),
        })
        .await?
    );
    let result: (String, i64, String) = sqlx_core::query_as::query_as(
        "SELECT reconciliation,received_cents,status FROM collection_results WHERE company_id=$1 AND family='PIX' AND reference=$2",
    )
    .bind(company)
    .bind(e2e)
    .fetch_one(pool)
    .await?;
    assert_eq!(result, ("CONCILIADO".into(), 4250, "RECEBIDO".into()));
    let pix_events: i64 = query_scalar(
        "SELECT count(*) FROM collection_events WHERE company_id=$1 AND family='PIX' AND reference=$2",
    )
    .bind(company)
    .bind(e2e)
    .fetch_one(pool)
    .await?;
    assert_eq!(pix_events, 1);

    let customer = Uuid::new_v4();
    assert_eq!(
        chamada(
            api,
            "/api/clientes",
            cookie,
            Some(json!({"id":customer,"name":"Cliente de teste"})),
            origin,
        )
        .await
        .status(),
        StatusCode::CREATED
    );
    let code = Uuid::new_v4();
    let billing = json!({
        "intent_id":code,
        "customer_id":customer,
        "original_cents":"9876",
        "due_on":(time::OffsetDateTime::now_utc()+time::Duration::days(3)).date(),
    });
    let issued = chamada(
        api,
        "/api/mock/cobrancas-v3",
        cookie,
        Some(billing.clone()),
        origin,
    )
    .await;
    assert_eq!(issued.status(), StatusCode::ACCEPTED);
    let replay = chamada(api, "/api/mock/cobrancas-v3", cookie, Some(billing), origin).await;
    assert_eq!(replay.status(), StatusCode::OK);
    query("UPDATE collection_events SET next_at='-infinity' WHERE company_id=$1 AND family='V3' AND reference=$2 AND state='AGUARDANDO'")
        .bind(company).bind(code.to_string()).execute(pool).await?;
    let app = App {
        db: pool.clone(),
        secure: true,
        origin: origin.into(),
        dummy: Arc::new(String::new()),
        workers: Arc::new(Semaphore::new(1)),
        bank: Arc::new(MockBank(pool.clone())),
        mfa_key: Arc::new([0; 32]),
    };
    assert!(recebimentos::worker::process_one(&app).await?);
    let pending: String = query_scalar(
        "SELECT status FROM collection_results WHERE company_id=$1 AND family='V3' AND reference=$2",
    )
    .bind(company)
    .bind(code.to_string())
    .fetch_one(pool)
    .await?;
    assert_eq!(pending, "A_RECEBER");
    assert_eq!(
        chamada(
            api,
            "/api/mock/cobrancas-v3/atualizar",
            cookie,
            Some(json!({"code":code,"action":"PIX"})),
            origin,
        )
        .await
        .status(),
        StatusCode::ACCEPTED
    );
    query("UPDATE collection_events SET next_at='-infinity' WHERE company_id=$1 AND family='V3' AND reference=$2 AND state='AGUARDANDO'")
        .bind(company).bind(code.to_string()).execute(pool).await?;
    assert!(recebimentos::worker::process_one(&app).await?);
    let paid: (String, i64, Option<String>) = sqlx_core::query_as::query_as(
        "SELECT reconciliation,received_cents,channel FROM collection_results WHERE company_id=$1 AND family='V3' AND reference=$2",
    )
    .bind(company)
    .bind(code.to_string())
    .fetch_one(pool)
    .await?;
    assert_eq!(paid, ("CONCILIADO".into(), 9876, Some("PIX".into())));
    let v3_events: i64 = query_scalar(
        "SELECT count(*) FROM collection_events WHERE company_id=$1 AND family='V3' AND reference=$2",
    )
    .bind(company)
    .bind(code.to_string())
    .fetch_one(pool)
    .await?;
    assert_eq!(v3_events, 2);
    Ok(())
}
