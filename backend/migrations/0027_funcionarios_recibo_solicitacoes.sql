CREATE TABLE receipt_employee_changes (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL REFERENCES companies(id),
    actor_id uuid NOT NULL,
    idempotency_key uuid NOT NULL,
    employee_id uuid NOT NULL,
    previous_name text,
    new_name text NOT NULL CHECK (length(trim(new_name)) BETWEEN 1 AND 120),
    approved_by uuid,
    approval_key uuid,
    approved_at timestamptz,
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (company_id, actor_id) REFERENCES users(company_id,id),
    FOREIGN KEY (company_id, approved_by) REFERENCES users(company_id,id),
    UNIQUE (company_id, actor_id, idempotency_key),
    UNIQUE (company_id, approved_by, approval_key),
    CHECK ((approved_by IS NULL AND approval_key IS NULL AND approved_at IS NULL)
      OR (approved_by IS NOT NULL AND approval_key IS NOT NULL AND approved_at IS NOT NULL AND approved_by <> actor_id))
);
CREATE INDEX receipt_employee_changes_pending ON receipt_employee_changes(company_id,created_at) WHERE approved_at IS NULL;

-- A empresa define explicitamente quem solicita e quem aprova; sem registro, bloqueia escritas.
CREATE TABLE receipt_company_authority (
    company_id uuid PRIMARY KEY REFERENCES companies(id),
    requester_id uuid NOT NULL,
    approver_id uuid NOT NULL,
    FOREIGN KEY (company_id, requester_id) REFERENCES users(company_id,id),
    FOREIGN KEY (company_id, approver_id) REFERENCES users(company_id,id),
    CHECK (requester_id <> approver_id)
);
