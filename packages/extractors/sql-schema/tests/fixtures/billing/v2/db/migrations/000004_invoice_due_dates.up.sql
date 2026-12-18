ALTER TABLE invoices ADD COLUMN due_on date;
ALTER TABLE invoices ALTER COLUMN number TYPE varchar(64);
ALTER TYPE invoice_status ADD VALUE 'uncollectible' AFTER 'paid';
COMMENT ON COLUMN invoices.due_on IS 'When payment is due';
