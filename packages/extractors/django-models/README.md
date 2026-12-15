---
description: "The core of django-schema, public so a team composes its own Django model conventions on top"
---

# Django models

`projections-extractor-django-models` is the core of the
[`django-schema`](../django-schema/README.md) built-in, public so a team can
encode its own conventions on top of it rather than fork it. The built-in is
this crate's default composition:

```rust
projections_extractor_django_models::collect(cx, projections_extractor_django_models::defaults())
```

An extension is a custom extractor in Rust: the same composition with passes of
its own, run as an extractor process by `main`:

```rust
fn main() -> std::process::ExitCode {
    projections_extractor_django_models::main(defaults().after(PASS_TABLES, [encrypted()]))
}
```

It runs the Python helper it ships with the project's own Python, and uses the
[Rust extractor SDK](../sdk/README.md). Add it from this repository at the
release of the Projections that runs it:

```toml
[dependencies]
projections-extractor-django-models = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
projections-extractor-sdk = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
```

## The core

The helper, `helper/django_schema.py`, runs with the interpreter `inputs.python`
names. It imports the settings module, blocks Django's database connections and
cursors, calls `django.setup()` and reads `apps.get_models()`. Whatever your own
code adds to the registry (a mixin's fields, a third-party app's models, an
automatic many-to-many table) is already there, because it ran. It writes
`Facts` (`django-models/v0`):

- `Model`: each concrete model of the apps the inputs keep, in the registry's
  order. It holds its `label` (`shop.Order`), `app`, `name` and `table`, its
  `managed`, `auto_created`, `tablespace` and `comment`, and the convention
  facts:
  - `class` and `bases`: the model class's qualified name and its bases in
    method resolution order (`inherits(class)`), so a mixin or abstract model is
    named, such as `shop.models.SoftDeleteModel`;
  - `attributes`: the plain public class attributes of the model and its bases
    (constants, and lists, tuples, sets or dictionaries of them), the nearest
    declaration of each name winning, such as `retention_days = 30`;
  - `declared`: the `Meta` options the model's own `Meta` declares
    (`declares(option)`), so an explicit `db_table` is told from the one Django
    derives;
  - `managers`: each manager's name and class.
- `Field`: each field with a column, in declaration order. It holds its `name`,
  `column`, `class` and `bases` (`is_a(class)`: a custom field type such as
  `shop.fields.EncryptedTextField`), how it `deconstructed`, as migrations write
  it (its `path`, `args` and `kwargs`; `option(name)`), its `primary_key`,
  `unique` and `db_index`, and the column `data` the built-in draws.
- The keys a model declares, as Django resolves them to columns: its composite
  `primary_key`, `unique_together`, `index_together`, its `Index`es and
  `Constraint`s with their deconstructed definitions.
- `Relation`: each foreign key and one-to-one field, with its columns, the
  columns it references (`pairs`), its `Target` model and table (and whether the
  inputs keep its app, `selected`), whether the database enforces it and what
  the ORM does on delete.
- The environment: the Django and Python versions, the settings, the backend,
  the apps kept, and each value recorded as null because it has no stable form
  (`limitations`).

Values are serialized as the built-in has always serialized them: defaults are
never evaluated, a callable is named by its import path, and a value with no
stable form is null. A convention fact with no stable form (an attribute, a
declared `Meta` option, a deconstructed option) is null too, and adds no
limitation, so the built-in's extraction is the same whatever the convention
facts hold.

`read(cx)` runs the helper for the definition `cx` runs: it returns
`Read::Facts`, or `Read::Extraction` for a pre-exported `inputs.snapshot` and
for a revision without the settings module, which need no drawing.
`Facts::from_value` reads facts, `build(facts, &passes)` draws an extraction
from them, `collect(cx, passes)` does both as the built-in does, and
`main(passes)` runs a composition as an extractor process.

## Passes

A `Pass` is a named step over the `Schema` passes share: the `facts`, the
`graph` drawn so far (`entities` and `relationships`, by ID) and the `metadata`.
`defaults()` is, in order:

| Pass                               | What it does                                                                                                     |
| ---------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| `tables` (`PASS_TABLES`)           | Draws each model's table, its columns, and each column's own primary key, unique key or index                    |
| `constraints` (`PASS_CONSTRAINTS`) | Draws each model's composite primary key, `unique_together` and `index_together` groups, indexes and constraints |
| `relations` (`PASS_RELATIONS`)     | Draws each foreign key (`foreign-key`, or `relation` without `db_constraint`) and what it references             |
| `metadata` (`PASS_METADATA`)       | Writes the framework, its versions, the settings, the backend and the limitations                                |

Compose with `before`, `after`, `replace` and `without`, by pass name. A
composition that names a pass it doesn't have fails, naming the passes it has.
Each default pass is a public function too (`tables`, `constraints`,
`relations`, `metadata`), and so are the steps they draw with (`table`,
`column`).

The graph draws as the built-in does, so an extension's items read alike:
`Graph::add_entity` draws an entity with the model's evidence (an ID drawn
already fails, as two models sharing a table do), `Graph::link` a relationship
once, `Graph::constraint` a key with its links, and `Graph::entity` finds one to
change. `table_id`, `column_id`, `constraint_id` and `edge_id` write the
built-in's IDs, each part percent-encoded and the parts joined with `/`:

- a table: `table:<table>`;
- a column: `column:<table ID>/<column>`;
- a key, index or constraint: `constraint:<table ID>/<type>/<name>`, or, without
  a name, its type and the JSON list of its columns;
- a relationship: `<kind>:<from>/<to>/<discriminator>` (`contains`,
  `constrains`, `references`, and a foreign key's column links, which name it).

Items an extension adds use kinds and ID prefixes of their own, so they never
collide with these.

## Extending

A team's conventions are passes. One after `tables` annotates tables and
columns; one after `metadata` can add limitations. This one is an invented
company's: Thistledown encrypts some columns with a custom field type, keeps
deleted rows with a soft-delete mixin, and names each table after its app:

```rust
use projections_extractor_django_models::{PASS_METADATA, PASS_TABLES, Pass, column_id, defaults, table_id};
use serde_json::{Value, json};

/// Marks each encrypted column, with the key it is encrypted under.
fn encrypted() -> Pass {
    Pass::new("encrypted", |schema| {
        for model in &schema.facts.models {
            for field in model.fields.iter().filter(|field| field.is_a("ledger.fields.EncryptedTextField")) {
                let key = field.option("key_id").cloned().unwrap_or(Value::Null);
                if let Some(column) = schema.graph.entity(&column_id(&model.table, &field.column)) {
                    column["data"]["encrypted"] = json!({"key": key});
                }
            }
        }
        Ok(())
    })
}

/// Marks each soft-deleted table with the column that stamps a deleted row and how long such a row is kept.
fn soft_delete() -> Pass {
    Pass::new("soft-delete", |schema| {
        for model in schema.facts.models.iter().filter(|model| model.inherits("ledger.models.SoftDeleteModel")) {
            let retention = model.attributes.get("retention_days").cloned().unwrap_or(Value::Null);
            if let Some(table) = schema.graph.entity(&table_id(&model.table)) {
                table["data"]["softDelete"] = json!({"column": "deleted_at", "retentionDays": retention});
            }
        }
        Ok(())
    })
}

/// Each table a model names itself must start with its app's label.
fn naming() -> Pass {
    Pass::new("naming", |schema| {
        for model in schema.facts.models.iter().filter(|model| model.declares("db_table")) {
            if !model.table.starts_with(&format!("{}_", model.app)) {
                if let Some(table) = schema.graph.entity(&table_id(&model.table)) {
                    table["data"]["namingViolation"] = json!(format!("expected a name starting {}_", model.app));
                }
            }
        }
        Ok(())
    })
}

fn main() -> std::process::ExitCode {
    projections_extractor_django_models::main(
        defaults()
            .after(PASS_TABLES, [encrypted(), soft_delete()])
            .after(PASS_METADATA, [naming()]),
    )
}
```

Every other item is the built-in's, under the same ID, so a comparison with the
built-in's extraction lines up. `tests/extend.rs` is this extension's
conformance test: it composes these passes over the facts the helper wrote for
[`django-schema/tests/fixtures/thistledown`](../django-schema/tests/fixtures/thistledown),
checks what they add and that everything the built-in draws is unchanged, and
that passes are replaced and left out by name, and a composition naming a pass
it lacks fails.

## Tests

`cargo test -p projections-extractor-django-models` runs the conformance test
and the library's own, and checks that the helper is valid Python without
importing Django. The facts the conformance test reads are pinned by
`django-schema/tests/output.rs`, which runs real Django (see the
[`django-schema` README](../django-schema/README.md#tests-and-ci-setup)).
