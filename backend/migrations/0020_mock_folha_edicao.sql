-- O nome original preserva a idempotência do cadastro após correções.
ALTER TABLE mock_payroll_employees ADD COLUMN original_name text;
UPDATE mock_payroll_employees SET original_name = name;
ALTER TABLE mock_payroll_employees ALTER COLUMN original_name SET NOT NULL;

CREATE TABLE mock_payroll_employee_name_changes (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL,
    employee_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    idempotency_key uuid NOT NULL,
    previous_name text NOT NULL,
    new_name text NOT NULL CHECK (length(trim(new_name)) BETWEEN 1 AND 120),
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (company_id, employee_id) REFERENCES mock_payroll_employees(company_id, id),
    FOREIGN KEY (company_id, actor_id) REFERENCES users(company_id, id),
    UNIQUE (company_id, actor_id, idempotency_key)
);
