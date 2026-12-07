---
description: "The schema a Django project's or library's committed migrations build (database/v0)"
---

# Django migrations — `database/v0`

`django-migrations` describes the tables a Django project's or reusable
library's committed migrations build on a new database, as `table`, `column` and
`constraint` entities. `contains`, `constrains`, `references`, `foreign-key` and
`relation` relationships connect them, with the identities
[`django-schema`](../django-schema/README.md) gives them. Every column has a
string `data.type`.

```json
{
  "id": "database",
  "extractor": "django-migrations",
  "inputs": { "apps": ["shop/**"], "userModel": "accounts.User" }
}
```

It reads files only: no Python, Django, project dependencies, settings or
database, and no `--trust`. Every revision can be read, however old its
dependencies, and a sweep reads each revision in about the time it takes to list
its files. [`django-schema`](../django-schema/README.md), which imports the
project and reads Django's model registry, is the alternative for a project that
wants exactly what Django builds at runtime, or has no migrations.

- `inputs.apps`: globs of the app directories to read (the directories that hold
  a `migrations/` package); without it, every app. A reusable library names its
  own package (`["mylibrary/**"]`).
- `inputs.exclude`: globs of app directories to leave out. Without it, apps
  under `test/`, `tests/`, `testing/`, `fixtures/`, `examples/`, `vendor/`,
  `site-packages/` and `node_modules/` are left out, so a library's test apps
  aren't read; `[]` reads them too. A glob ending in `/**` also matches the
  directory itself.
- `inputs.userModel`: the model `settings.AUTH_USER_MODEL` names, as
  `app_label.ModelName`; default `auth.User`. `explore` sets it to the one the
  project's settings set.
- `inputs.swappable`: the models other swappable settings name, as
  `{"SETTING": "app_label.ModelName"}`.
- `inputs.fields`: the Django field class each custom field class stands for, as
  `{"package.fields.MoneyField": "DecimalField"}`.
- `inputs.backend`: the backend whose column types `databaseType` shows:
  `postgresql` (default), `mysql` or `sqlite`.

## How migrations are read

An app is a directory with a `migrations/` package (a `migrations/__init__.py`).
Its label is the `label` its `apps.py` `AppConfig` declares (the
`default = True` one's when several do), else the directory's name. Its
migrations are the package's modules, except `__init__.py` and those starting
with `_` or `~`, as Django loads them; a module without a `Migration` class is
passed over with a diagnostic. Two apps with one label fail, naming both.

Each module is read without Python: its imports (so `models.CharField`,
`django.db.models.deletion.CASCADE` and `settings.AUTH_USER_MODEL` are known by
what they name) and the `Migration` class's `dependencies`, `replaces`,
`run_before` and `operations`. Values are literals, names, attribute paths and
calls; anything else (an operator, a lambda, a comprehension, an f-string) is
kept as its source text, never evaluated. A module Python couldn't tokenize (an
unterminated string or bracket) fails with its file and line.

Migrations apply in their dependency order across apps: each after the
migrations its `dependencies` name (`__first__` and `__latest__` included, and
`swappable_dependency(settings.AUTH_USER_MODEL)` as the user model's app),
before those its `run_before` names, otherwise by app label and name. A squashed
migration (one with `replaces`) stands in for the migrations it replaces, as on
a new database, and dependencies on those depend on it. A dependency on a
migration an app read doesn't have is passed over with a diagnostic; one on an
app outside those read is ignored. A cycle fails, naming its migrations.

Operations change the state as Django's `state_forwards` does:

- `CreateModel` (fields, `db_table`, `db_table_comment`, `db_tablespace`,
  `managed`, `proxy`, `swappable`, `order_with_respect_to`, `unique_together`,
  `index_together`, `indexes` and `constraints`), `DeleteModel` and
  `RenameModel`, which renames the relations to the model too;
- `AddField`, `RemoveField`, `AlterField` (a default with
  `preserve_default=False` only filled existing rows, so it isn't kept) and
  `RenameField`, which renames the field in its model's groups, indexes and
  constraints too;
- `AlterUniqueTogether`, `AlterIndexTogether`, `AddIndex`, `RemoveIndex`,
  `RenameIndex`, `AddConstraint`, `RemoveConstraint` and `AlterConstraint`, and
  PostgreSQL's `AddIndexConcurrently`, `RemoveIndexConcurrently` and
  `AddConstraintNotValid`;
- `AlterModelTable`, `AlterModelTableComment`, `AlterModelOptions` (`managed`)
  and `AlterOrderWithRespectTo` (the `_order` column);
- `SeparateDatabaseAndState` and `RunSQL`'s `state_operations`, whose state
  operations apply;
- `CreateExtension` and PostgreSQL's extension operations, listed in
  `metadata.extensions`.

`RunSQL` and `RunPython`, operations Django doesn't define, custom field classes
and relations to a swappable setting no input names are opaque: each is listed
in `metadata.opaque` with its kind, file and line, and counted in
`metadata.limitations`, never interpreted. An operation on a model no earlier
migration creates is passed over with a diagnostic.

## What the extraction contains

- `table`: one per concrete model (proxy models and a swapped-out model have
  none), identified by its `db_table` (`table:<db_table>`), Django's
  `<app_label>_<model>` without one. Data: `app`, `model`, `managed`,
  `autoCreated`, `comment`, `tablespace`. A many-to-many field without a
  `through` model adds the table Django creates for it (`<table>_<field>`, or
  its `db_table`): an automatic key, a key column to each model
  (`from_<model>_id` and `to_<model>_id` for a model to itself) and their unique
  pair.
- `column`: one per field with a column, named by its `db_column` or the field's
  name (`<name>_id` for a `ForeignKey` or `OneToOneField`). Data: `type`,
  Django's internal field type (`CharField` for an `EmailField`, as
  `Field.get_internal_type()` reports it); `databaseType`, the column type
  Django's schema editor writes for `inputs.backend` (`varchar(200)`,
  `numeric(10, 2)`, `timestamp with time zone`; a key column takes its target's
  key type), or null when it depends on more than the migration says;
  `fieldClass`, `field`, `nullable`, `primaryKey`, `unique`, `maxLength`,
  `autoCreated`, `hasDefault`, `default`, `dbDefault`, `precision`, `scale`,
  `autoNow`, `autoNowAdd`, `comment`, `collation`, `tablespace`, `generated` and
  `persisted`. A model without a primary key field has Django's automatic `id`.
  A custom field class's column has its class path as its `type`, no
  `databaseType` and `custom: true`, unless `inputs.fields` maps it.
- `constraint`: primary keys (a `CompositePrimaryKey`'s too), unique fields and
  indexed fields (a key column is indexed unless `db_index=False`),
  `unique_together` and `index_together` groups, `Meta.indexes` and
  `Meta.constraints` (`unique`, `check`, or `constraint` for another class, with
  their deconstructed `definition` and, for an index, each column's order), and
  foreign keys (`foreign-key`, or `relation` with `db_constraint=False`),
  identified as `django-schema` identifies them. A key's data has its `target`
  table, `targetModel`, `references`, `databaseConstraint` and `onDelete`, the
  ORM callable.

Values are data, never evaluated: literals are JSON, a name is
`{"callable": "django.utils.timezone.now"}`, a setting `{"setting": "..."}`, a
call `{"call": ..., "args": [...], "kwargs": {...}}` and anything else
`{"expression": "<source>"}`.

A key to a model outside the apps read links to no table. Its `target` names
Django's own table for `auth`, `contenttypes`, `sites`, `sessions`, `admin`,
`flatpages` and `redirects` models (`table:auth_user`), with their key's type;
other models are listed in `metadata.externalModels`.

Each item's evidence names the migration file and line that last declared it.
Metadata records the backend, the user model, each app's label, path, number of
migration modules and latest migration applied, extensions, external models,
opaque content and the limitations.

## Limits

- This is the schema the migrations build, not a live database, and not model
  changes without a migration yet; `makemigrations --check` finds those.
- `MIGRATION_MODULES`, database routers and settings aren't read, and nothing a
  `RunSQL` or `RunPython` does to the schema is.
- An automatic many-to-many table's key has the class of its model's automatic
  key (Django uses the app's `default_auto_field`).

## Tests

```sh
cargo test -p projections-extractor-django-migrations
```

The tests read `tests/fixtures/bookshop`, a synthetic project of three apps (one
labelled by its `apps.py`, one with a squashed migration, a renamed model and
field, a swappable user model, an automatic many-to-many table, a state-only
table rename, opaque SQL, Python and a custom field class) and a test app left
out, against `tests/fixtures/bookshop.expected.json`.
