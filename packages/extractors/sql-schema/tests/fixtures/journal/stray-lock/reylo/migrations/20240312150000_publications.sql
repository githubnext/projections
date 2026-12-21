create table publications (
  id bigint generated always as identity primary key,
  title text not null
);

alter table entries add column publication_id bigint references publications (id);
alter table authors alter column name drop not null;
