-- Documentos demonstrativos; não criam instruções de pagamento.
CREATE TABLE mock_payroll_documents (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL,
    employee_id uuid NOT NULL,
    actor_id uuid NOT NULL,
    idempotency_key uuid NOT NULL,
    kind text NOT NULL CHECK (kind IN ('DECIMO_TERCEIRO','COMPLEMENTAR')),
    reference_year integer,
    installment smallint,
    document_date date NOT NULL,
    closure_id uuid,
    amount_cents bigint NOT NULL CHECK (amount_cents BETWEEN -999999999999 AND 999999999999),
    description text NOT NULL CHECK (length(trim(description)) BETWEEN 1 AND 500),
    employee_name text NOT NULL,
    company_name text NOT NULL,
    finalized_at timestamptz,
    finalized_by uuid,
    finalization_key uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (company_id,employee_id) REFERENCES mock_payroll_employees(company_id,id),
    FOREIGN KEY (company_id,actor_id) REFERENCES users(company_id,id),
    FOREIGN KEY (company_id,finalized_by) REFERENCES users(company_id,id),
    FOREIGN KEY (company_id,closure_id) REFERENCES mock_payroll_closures(company_id,id),
    UNIQUE (company_id,actor_id,idempotency_key),
    UNIQUE (company_id,finalized_by,finalization_key),
    CHECK ((finalized_at IS NULL AND finalized_by IS NULL AND finalization_key IS NULL) OR
           (finalized_at IS NOT NULL AND finalized_by IS NOT NULL AND finalization_key IS NOT NULL)),
    CHECK ((kind='DECIMO_TERCEIRO' AND reference_year BETWEEN 1900 AND 9999 AND installment IN (1,2) AND closure_id IS NULL AND amount_cents > 0) OR
           (kind='COMPLEMENTAR' AND reference_year IS NULL AND installment IS NULL AND closure_id IS NOT NULL AND amount_cents <> 0))
);
CREATE UNIQUE INDEX mock_payroll_thirteenth_unique ON mock_payroll_documents(company_id,employee_id,reference_year,installment) WHERE kind='DECIMO_TERCEIRO';
