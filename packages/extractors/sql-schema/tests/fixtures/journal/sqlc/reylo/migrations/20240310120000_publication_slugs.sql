-- Written on a branch before 20240312150000_publications.sql, and merged after it.
alter table publications add column slug text not null;
create unique index publications_slug_key on publications (slug);
