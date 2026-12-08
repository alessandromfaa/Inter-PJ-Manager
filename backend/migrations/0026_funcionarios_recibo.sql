-- Cadastro mínimo para seleção em recibos; não contém remuneração ou chaves bancárias.
CREATE TABLE receipt_employees (
    id uuid PRIMARY KEY,
    company_id uuid NOT NULL REFERENCES companies(id),
    name text NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 120),
    active boolean NOT NULL DEFAULT true,
    created_at timestamptz NOT NULL DEFAULT now(),
    UNIQUE (company_id,id)
);
CREATE UNIQUE INDEX receipt_employees_company_name ON receipt_employees(company_id,lower(trim(name)));
