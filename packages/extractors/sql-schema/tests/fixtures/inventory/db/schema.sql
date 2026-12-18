-- The inventory service's schema, applied by hand: no ORM and no migration tool.
SET client_min_messages = warning;

CREATE EXTENSION IF NOT EXISTS citext;
CREATE SCHEMA audit;

CREATE TYPE public.stock_state AS ENUM ('in_stock', 'reserved', 'shipped');

CREATE TABLE public.warehouses (
    id integer GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    code citext NOT NULL,
    city text NOT NULL,
    capacity integer DEFAULT 1000,
    CONSTRAINT warehouses_code_key UNIQUE (code)
);
COMMENT ON TABLE public.warehouses IS 'Where stock is kept';

CREATE TABLE public.items (
    sku text PRIMARY KEY,
    warehouse_id integer NOT NULL REFERENCES public.warehouses,
    state public.stock_state NOT NULL DEFAULT 'in_stock',
    weight_grams numeric(10, 2),
    tags text[] DEFAULT '{}'::text[],
    volume numeric GENERATED ALWAYS AS (weight_grams / 1000) STORED,
    CONSTRAINT items_weight_positive CHECK (weight_grams > 0)
);

CREATE INDEX items_state_idx ON public.items USING btree (state) WHERE state <> 'shipped';
CREATE UNIQUE INDEX items_lower_sku_idx ON public.items (lower(sku));

CREATE TABLE audit.events (
    id bigint NOT NULL,
    item_sku text REFERENCES public.items (sku) ON DELETE SET NULL,
    at timestamp with time zone NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (id)
);

CREATE FUNCTION audit.record() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO audit.events (id, item_sku) VALUES (nextval('audit.events_id_seq'), NEW.sku);
    RETURN NEW;
END;
$$;

CREATE TRIGGER items_audit AFTER UPDATE ON public.items FOR EACH ROW EXECUTE FUNCTION audit.record();

CREATE VIEW public.shipped_items AS
    SELECT sku, warehouse_id FROM public.items WHERE state = 'shipped';

CREATE MATERIALIZED VIEW public.warehouse_load AS
    SELECT warehouse_id, count(*) AS items FROM public.items GROUP BY warehouse_id;

GRANT SELECT ON public.items TO reporting;
