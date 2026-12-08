-- Ajustes são fictícios, auditáveis e não alteram fechamentos existentes.
CREATE TABLE mock_payroll_adjustments (
    sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id uuid NOT NULL UNIQUE,
    company_id uuid NOT NULL,
    employee_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    idempotency_key uuid NOT NULL,
    payment_date date NOT NULL CHECK (extract(day FROM payment_date) IN (5,20)),
    final_cents bigint CHECK (final_cents BETWEEN 0 AND 999999999999),
    justification text NOT NULL CHECK (length(trim(justification)) BETWEEN 1 AND 500),
    review_hash text NOT NULL,
    result_json text,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (company_id, employee_id) REFERENCES mock_payroll_employees(company_id, id),
    FOREIGN KEY (company_id, actor_id) REFERENCES users(company_id, id),
    UNIQUE (company_id, actor_id, idempotency_key)
);
CREATE INDEX mock_payroll_adjustments_period ON mock_payroll_adjustments(company_id, employee_id, payment_date, sequence DESC);

ALTER TABLE mock_payroll_closures ADD COLUMN adjustment_cents numeric(38,0) NOT NULL DEFAULT 0;
ALTER TABLE mock_payroll_closures ADD COLUMN adjustment_justification text;
DO $$
DECLARE constraint_name text;
BEGIN
    SELECT conname INTO STRICT constraint_name FROM pg_constraint
    WHERE conrelid = 'mock_payroll_closures'::regclass AND contype = 'c'
      AND pg_get_constraintdef(oid) LIKE '%total_cents =%base_cents%production_cents%';
    EXECUTE format('ALTER TABLE mock_payroll_closures DROP CONSTRAINT %I', constraint_name);
END $$;
ALTER TABLE mock_payroll_closures ADD CONSTRAINT mock_payroll_closures_total_check
    CHECK (total_cents = base_cents + production_cents - absences_cents - advances_cents + adjustment_cents);
