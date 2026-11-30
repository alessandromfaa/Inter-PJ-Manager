-- Liquidação exclusivamente demonstrativa; não indica crédito bancário.
ALTER TABLE mock_payroll_payment_requests
    ADD COLUMN settled_by uuid,
    ADD COLUMN settled_at timestamptz,
    ADD COLUMN settlement_idempotency_key uuid,
    ADD CONSTRAINT mock_payroll_settlement_actor_fk FOREIGN KEY (company_id, settled_by) REFERENCES users(company_id, id),
    ADD CONSTRAINT mock_payroll_settlement_key UNIQUE (company_id, settled_by, settlement_idempotency_key),
    ADD CONSTRAINT mock_payroll_settlement_requires_schedule CHECK (
        (settled_by IS NULL AND settled_at IS NULL AND settlement_idempotency_key IS NULL)
        OR (settled_by IS NOT NULL AND settled_at IS NOT NULL AND settlement_idempotency_key IS NOT NULL AND scheduled_at IS NOT NULL)
    );
