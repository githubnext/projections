create table invoices (
  id bigint generated always as identity primary key,
  total_cents bigint not null
);
