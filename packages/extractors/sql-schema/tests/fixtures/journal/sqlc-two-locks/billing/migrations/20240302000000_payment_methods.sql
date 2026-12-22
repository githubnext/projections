-- Written on a branch before 20240305000000_payments.sql, and merged after it.
alter table payments add column method text not null;
