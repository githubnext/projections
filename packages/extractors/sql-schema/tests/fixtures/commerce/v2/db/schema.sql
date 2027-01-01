CREATE SCHEMA catalog;
CREATE SCHEMA billing;
CREATE SCHEMA fulfillment;
CREATE SCHEMA audit;

CREATE TYPE billing.invoice_state AS ENUM ('draft', 'open', 'paid', 'void');
CREATE TYPE fulfillment.shipment_status AS ENUM ('pending', 'packed', 'shipped', 'delivered', 'returned');

CREATE TABLE public.organizations (
  id bigserial PRIMARY KEY,
  name text NOT NULL,
  slug varchar(64) NOT NULL UNIQUE,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE public.users (
  id bigserial PRIMARY KEY,
  email varchar(320) NOT NULL UNIQUE,
  display_name text,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE public.memberships (
  id bigserial PRIMARY KEY,
  organization_id bigint NOT NULL REFERENCES public.organizations (id),
  user_id bigint NOT NULL REFERENCES public.users (id),
  role varchar(32) NOT NULL DEFAULT 'member'
);
CREATE TABLE public.api_tokens (
  id bigserial PRIMARY KEY,
  user_id bigint NOT NULL REFERENCES public.users (id),
  digest bytea NOT NULL,
  expires_at timestamptz
);

CREATE TABLE catalog.categories (
  id bigserial PRIMARY KEY,
  parent_id bigint REFERENCES catalog.categories (id),
  name text NOT NULL
);
CREATE TABLE catalog.products (
  id bigserial PRIMARY KEY,
  organization_id bigint NOT NULL REFERENCES public.organizations (id),
  title varchar(200) NOT NULL,
  description text,
  archived boolean NOT NULL DEFAULT false
);
CREATE TABLE catalog.product_categories (
  product_id bigint NOT NULL REFERENCES catalog.products (id),
  category_id bigint NOT NULL REFERENCES catalog.categories (id),
  PRIMARY KEY (product_id, category_id)
);
CREATE TABLE catalog.product_variants (
  id bigserial PRIMARY KEY,
  product_id bigint NOT NULL REFERENCES catalog.products (id),
  sku varchar(64) NOT NULL UNIQUE,
  weight_grams integer
);
CREATE TABLE catalog.price_lists (
  id bigserial PRIMARY KEY,
  organization_id bigint NOT NULL REFERENCES public.organizations (id),
  currency char(3) NOT NULL
);
CREATE TABLE catalog.prices (
  id bigserial PRIMARY KEY,
  price_list_id bigint NOT NULL REFERENCES catalog.price_lists (id),
  variant_id bigint NOT NULL REFERENCES catalog.product_variants (id),
  amount_cents bigint NOT NULL
);
CREATE TABLE catalog.warehouses (
  id bigserial PRIMARY KEY,
  organization_id bigint NOT NULL REFERENCES public.organizations (id),
  name text NOT NULL,
  country char(2) NOT NULL
);
CREATE TABLE catalog.inventory_items (
  id bigserial PRIMARY KEY,
  variant_id bigint NOT NULL REFERENCES catalog.product_variants (id),
  warehouse_id bigint NOT NULL REFERENCES catalog.warehouses (id),
  on_hand integer NOT NULL DEFAULT 0
);

CREATE TABLE billing.plans (
  id bigserial PRIMARY KEY,
  name text NOT NULL,
  monthly_cents bigint NOT NULL
);
CREATE TABLE billing.customers (
  id bigserial PRIMARY KEY,
  organization_id bigint NOT NULL REFERENCES public.organizations (id),
  email varchar(320) NOT NULL,
  tax_id varchar(32)
);
CREATE TABLE billing.subscriptions (
  id bigserial PRIMARY KEY,
  customer_id bigint NOT NULL REFERENCES billing.customers (id),
  plan_id bigint NOT NULL REFERENCES billing.plans (id),
  renews_at timestamptz NOT NULL
);
CREATE TABLE catalog.tax_rates (
  id bigserial PRIMARY KEY,
  country char(2) NOT NULL,
  rate numeric(5,4) NOT NULL
);
CREATE TABLE billing.invoices (
  id bigserial PRIMARY KEY,
  customer_id bigint NOT NULL REFERENCES billing.customers (id),
  subscription_id bigint REFERENCES billing.subscriptions (id),
  state billing.invoice_state NOT NULL DEFAULT 'draft',
  issued_at timestamptz
);
CREATE TABLE billing.invoice_lines (
  id bigserial PRIMARY KEY,
  invoice_id bigint NOT NULL REFERENCES billing.invoices (id),
  variant_id bigint REFERENCES catalog.product_variants (id),
  tax_rate_id bigint REFERENCES catalog.tax_rates (id),
  amount_cents bigint NOT NULL
);
CREATE TABLE billing.payment_methods (
  id bigserial PRIMARY KEY,
  customer_id bigint NOT NULL REFERENCES billing.customers (id),
  brand varchar(32) NOT NULL,
  last4 char(4) NOT NULL
);
CREATE TABLE billing.payments (
  id bigserial PRIMARY KEY,
  invoice_id bigint NOT NULL REFERENCES billing.invoices (id),
  payment_method_id bigint REFERENCES billing.payment_methods (id),
  amount_cents bigint NOT NULL,
  captured_at timestamptz
);
CREATE TABLE billing.refunds (
  id bigserial PRIMARY KEY,
  payment_id bigint NOT NULL REFERENCES billing.payments (id),
  amount_cents bigint NOT NULL
);
CREATE TABLE billing.credit_notes (
  id bigserial PRIMARY KEY,
  invoice_id bigint NOT NULL REFERENCES billing.invoices (id),
  reason text
);

CREATE TABLE fulfillment.carriers (
  id bigserial PRIMARY KEY,
  name text NOT NULL,
  tracking_url text
);
CREATE TABLE fulfillment.orders (
  id bigserial PRIMARY KEY,
  customer_id bigint NOT NULL REFERENCES billing.customers (id),
  invoice_id bigint REFERENCES billing.invoices (id),
  placed_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE fulfillment.order_lines (
  id bigserial PRIMARY KEY,
  order_id bigint NOT NULL REFERENCES fulfillment.orders (id),
  variant_id bigint NOT NULL REFERENCES catalog.product_variants (id),
  quantity integer NOT NULL
);
CREATE TABLE fulfillment.shipments (
  id bigserial PRIMARY KEY,
  order_id bigint NOT NULL REFERENCES fulfillment.orders (id),
  carrier_id bigint REFERENCES fulfillment.carriers (id),
  warehouse_id bigint REFERENCES catalog.warehouses (id),
  status fulfillment.shipment_status NOT NULL DEFAULT 'pending'
);
CREATE TABLE fulfillment.shipment_items (
  shipment_id bigint NOT NULL REFERENCES fulfillment.shipments (id),
  order_line_id bigint NOT NULL REFERENCES fulfillment.order_lines (id),
  quantity integer NOT NULL,
  PRIMARY KEY (shipment_id, order_line_id)
);
CREATE TABLE fulfillment.returns (
  id bigserial PRIMARY KEY,
  order_id bigint NOT NULL REFERENCES fulfillment.orders (id),
  refund_id bigint REFERENCES billing.refunds (id),
  reason text
);
CREATE TABLE fulfillment.return_items (
  return_id bigint NOT NULL REFERENCES fulfillment.returns (id),
  order_line_id bigint NOT NULL REFERENCES fulfillment.order_lines (id),
  PRIMARY KEY (return_id, order_line_id)
);

CREATE TABLE audit.retention_policies (
  id bigserial PRIMARY KEY,
  organization_id bigint NOT NULL REFERENCES public.organizations (id),
  keep_days integer NOT NULL DEFAULT 365
);
CREATE TABLE audit.events (
  id bigserial PRIMARY KEY,
  actor_id bigint REFERENCES public.users (id),
  organization_id bigint NOT NULL REFERENCES public.organizations (id),
  action varchar(64) NOT NULL,
  occurred_at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE audit.event_payloads (
  event_id bigint PRIMARY KEY REFERENCES audit.events (id),
  body jsonb NOT NULL
);
