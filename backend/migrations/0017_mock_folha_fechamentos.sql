-- Fechamentos são somente demonstrações; não representam autorização ou pagamento.
CREATE TABLE mock_payroll_closures (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL,
    employee_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    idempotency_key uuid NOT NULL,
    payment_date date NOT NULL CHECK (extract(day FROM payment_date) IN (5, 20)),
    base_cents numeric(38,0) NOT NULL,
    absences_cents numeric(38,0) NOT NULL,
    advances_cents numeric(38,0) NOT NULL,
    production_cents numeric(38,0) NOT NULL,
    total_cents numeric(38,0) NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (company_id, employee_id) REFERENCES mock_payroll_employees(company_id, id),
    FOREIGN KEY (company_id, actor_id) REFERENCES users(company_id, id),
    UNIQUE (company_id, employee_id, payment_date),
    UNIQUE (company_id, actor_id, idempotency_key),
    CHECK (total_cents = base_cents + production_cents - absences_cents - advances_cents)
);
