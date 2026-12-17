-- PostgreSQL 18 lets two tables, and an index, share a constraint's name: each rename is its own.
CREATE TABLE owners (id integer PRIMARY KEY);
CREATE TABLE invoices (id integer PRIMARY KEY, owner_id integer, CONSTRAINT owner_fk FOREIGN KEY (owner_id) REFERENCES owners (id));
CREATE TABLE receipts (id integer PRIMARY KEY, owner_id integer, CONSTRAINT owner_fk FOREIGN KEY (owner_id) REFERENCES owners (id));
CREATE INDEX owner_fk ON owners (id);
ALTER TABLE invoices RENAME CONSTRAINT owner_fk TO invoices_owner_fk;
ALTER INDEX owner_fk RENAME TO owners_id_idx;
