CREATE TABLE payments (
    id bigserial PRIMARY KEY,
    invoice_id bigint NOT NULL,
    amount_cents integer NOT NULL CHECK (amount_cents > 0),
    method text NOT NULL,
    received_at timestamptz NOT NULL DEFAULT now(),
    CONSTRAINT payments_invoice_id_fkey FOREIGN KEY (invoice_id) REFERENCES invoices (id) ON DELETE RESTRICT
);

CREATE INDEX payments_invoice_id_received_at_idx ON payments (invoice_id, received_at DESC);
