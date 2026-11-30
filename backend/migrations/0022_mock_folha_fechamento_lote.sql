CREATE TABLE mock_payroll_bulk_closures (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL REFERENCES companies(id),
    actor_id uuid NOT NULL,
    idempotency_key uuid NOT NULL,
    payment_date date NOT NULL CHECK (extract(day FROM payment_date) IN (5, 20)),
    report_hash text NOT NULL CHECK (report_hash ~ '^[0-9a-f]{64}$'),
    created_count integer NOT NULL DEFAULT 0 CHECK (created_count >= 0),
    skipped_count integer NOT NULL DEFAULT 0 CHECK (skipped_count >= 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (company_id, actor_id) REFERENCES users(company_id, id),
    UNIQUE (company_id, actor_id, idempotency_key)
);
