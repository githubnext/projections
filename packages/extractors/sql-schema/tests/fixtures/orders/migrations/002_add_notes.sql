DO $$ BEGIN
  CREATE TYPE money_cents AS (amount bigint, currency char(3));
EXCEPTION WHEN duplicate_object THEN NULL;
END $$;

ALTER TABLE orders ADD COLUMN notes text;
ALTER TABLE orders ADD COLUM oops;
ALTER TABLE orders ADD COLUMN refund money_cents;
ALTER TABLE customers ADD COLUMN tier varchr(20);
ALTER TABLE orders ADD COLUMN shipping_tier varchr(20);
CREATE INDEX orders_customer_idx ON orders(customer_id);
