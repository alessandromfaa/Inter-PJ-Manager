-- Cancelamento preserva o rascunho e libera uma nova tentativa de 13º.
ALTER TABLE mock_payroll_documents
    ADD COLUMN cancelled_at timestamptz,
    ADD COLUMN cancelled_by uuid,
    ADD COLUMN cancellation_key uuid,
    ADD COLUMN cancellation_reason text,
    ADD FOREIGN KEY (company_id,cancelled_by) REFERENCES users(company_id,id),
    ADD UNIQUE (company_id,cancelled_by,cancellation_key),
    ADD CHECK ((cancelled_at IS NULL AND cancelled_by IS NULL AND cancellation_key IS NULL AND cancellation_reason IS NULL)
        OR (cancelled_at IS NOT NULL AND cancelled_by IS NOT NULL AND cancellation_key IS NOT NULL AND length(trim(cancellation_reason)) BETWEEN 1 AND 500 AND finalized_at IS NULL));
DROP INDEX mock_payroll_thirteenth_unique;
CREATE UNIQUE INDEX mock_payroll_thirteenth_unique ON mock_payroll_documents(company_id,employee_id,reference_year,installment)
    WHERE kind='DECIMO_TERCEIRO' AND cancelled_at IS NULL;
