-- Solicitações fictícias, sem envio ou agendamento bancário.
ALTER TABLE mock_payroll_closures ADD CONSTRAINT mock_payroll_closures_company_id_key UNIQUE (company_id, id);

CREATE TABLE mock_payroll_payment_requests (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL,
    closure_id uuid NOT NULL,
    creator_id uuid NOT NULL,
    idempotency_key uuid NOT NULL,
    approved_by uuid,
    approved_at timestamptz,
    approval_idempotency_key uuid,
    scheduled_by uuid,
    scheduled_at timestamptz,
    schedule_idempotency_key uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (company_id, closure_id) REFERENCES mock_payroll_closures(company_id, id),
    FOREIGN KEY (company_id, creator_id) REFERENCES users(company_id, id),
    FOREIGN KEY (company_id, approved_by) REFERENCES users(company_id, id),
    FOREIGN KEY (company_id, scheduled_by) REFERENCES users(company_id, id),
    UNIQUE (company_id, closure_id),
    UNIQUE (company_id, creator_id, idempotency_key),
    UNIQUE (company_id, approved_by, approval_idempotency_key),
    UNIQUE (company_id, scheduled_by, schedule_idempotency_key),
    CHECK ((approved_by IS NULL AND approved_at IS NULL AND approval_idempotency_key IS NULL)
        OR (approved_by IS NOT NULL AND approved_at IS NOT NULL AND approval_idempotency_key IS NOT NULL AND approved_by <> creator_id)),
    CHECK ((scheduled_by IS NULL AND scheduled_at IS NULL AND schedule_idempotency_key IS NULL)
        OR (scheduled_by IS NOT NULL AND scheduled_at IS NOT NULL AND schedule_idempotency_key IS NOT NULL AND approved_at IS NOT NULL))
);
