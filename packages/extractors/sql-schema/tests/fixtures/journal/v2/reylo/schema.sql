create table authors (
  id bigint generated always as identity primary key,
  email text not null unique,
  name text
);

create table publications (
  id bigint generated always as identity primary key,
  title text not null,
  slug text not null
);

create unique index publications_slug_key on publications (slug);

create table entries (
  id bigint generated always as identity primary key,
  author_id bigint not null references authors (id),
  title text not null,
  body text not null,
  created_at timestamptz not null default now(),
  publication_id bigint references publications (id)
);

create table tags (
  entry_id bigint not null references entries (id) on delete cascade,
  tag text not null,
  primary key (entry_id, tag)
);
