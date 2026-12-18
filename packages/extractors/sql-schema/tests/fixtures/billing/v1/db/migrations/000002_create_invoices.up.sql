CREATE TYPE invoice_status AS ENUM ('draft', 'open', 'paid', 'void');

CREATE TABLE invoices (
    id bigserial PRIMARY KEY,
    customer_id bigint NOT NULL REFERENCES customers (id) ON DELETE CASCADE,
    number varchar(32) NOT NULL,
    status invoice_status NOT NULL DEFAULT 'draft',
    total_cents integer NOT NULL CHECK (total_cents >= 0),
    issued_on date,
    CONSTRAINT invoices_number_key UNIQUE (number)
);

CREATE INDEX invoices_customer_id_idx ON invoices (customer_id);
