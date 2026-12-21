create table tags (
  entry_id bigint not null references entries (id) on delete cascade,
  tag text not null,
  primary key (entry_id, tag)
);
