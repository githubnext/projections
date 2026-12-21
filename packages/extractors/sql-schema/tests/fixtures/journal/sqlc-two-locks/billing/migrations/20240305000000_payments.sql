create table payments (
  id bigint generated always as identity primary key,
  invoice_id bigint not null references invoices (id)
);
