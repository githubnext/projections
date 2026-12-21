---
description: "The core of django-migrations, public so a team composes its own migration operations on top"
---

# Django

`projections-extractor-django` is the core of the
[`django-migrations`](../django-migrations/README.md) built-in, public so a team
can encode its own conventions on top of it rather than fork it. The built-in is
this crate's default composition:

```rust
projections_extractor_django::extract(cx, projections_extractor_django::defaults)
```

An extension is a custom extractor in Rust: the same composition with stages of
its own, run as an extractor process by `main`:

```rust
fn main() -> std::process::ExitCode {
    projections_extractor_django::main(|options| {
        defaults(options).replace(STAGE_STATE, state_stage(options.swappable.clone(), audit()))
    })
}
```

It reads Python itself, with no interpreter, and uses the
[Rust extractor SDK](../sdk/README.md). Add it from this repository at the
release of the Projections that runs it:

```toml
[dependencies]
projections-extractor-django = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
projections-extractor-sdk = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
```

## The core

- `discover(files)` finds the apps (directories with a `migrations/` package)
  and their migration modules, `label` an app's label (its `apps.py`
  `AppConfig`'s, else its directory's), and `options(definition)` reads the
  inputs once into `Options`: the apps and exclusions, the backend, the
  swappable models (a `Swappable`: the user model and other settings' models)
  and the custom field classes.
- Each `Migration` is read with its dependencies and its operations, every name
  in them resolved through the module's imports to a dotted path (a `Call` of an
  `Expr::Name`), and ordered by its dependencies across apps. Both are public
  for a stage to reuse: `python::parse` reads a module's imports, assignments
  and classes, `migrations::read` a migration from its source, and
  `migrations::order` orders migrations again after a stage changes them.
- A `State` is what the migrations build, as Django's `state_forwards` builds
  it: each `Model` with its `Field`s, options and `Item`s (indexes and
  constraints), the extensions created, and what is `Opaque` (SQL, Python code,
  operations it doesn't know).
- `Operations` is how calls are replayed into the state: `Operations::django()`
  is Django's operations and its PostgreSQL extensions', by class name; a
  project's own or another library's is defined by its dotted path (a
  migration's own class named like one of Django's stays opaque). An `Operation`
  replays an `Op` (its `call`, the `app`, the `migration`, its `origin`) into
  the `State`: with the state's own replays (`create_model`, `add_field`,
  `add_item`, … are public), or by standing for Django operations:
  `Op::expand(state, python)` replays the operations `python` writes (a list's
  items, with `migrations` and `models` imported from `django.db`) at the
  operation's line. A call `operations` lacks is listed in `metadata.opaque`.

## Stages

A `Stage` is a named step over the `Database` stages share: the extractor's
context (`cx`), the `apps`, the ordered `migrations`, the `state`, and the
`entities`, `relationships`, `opaque` content, `external` models, `notes` and
more `metadata`, with the `backend` and `user_model` they were drawn with.
`defaults(options)` is, in order:

| Stage                          | What it does                                                                                     |
| ------------------------------ | ------------------------------------------------------------------------------------------------ |
| `django-migrations/files`      | Finds the apps `inputs.apps` and `inputs.exclude` choose and their migrations.                   |
| `django-migrations/migrations` | Parses the migrations and orders them by their dependencies; two apps with one label fail.       |
| `django-migrations/state`      | Replays their operations, in order, with the `Operations` it's given (Django's in the built-in). |
| `django-migrations/entities`   | Draws each table, its columns, keys, indexes and constraints, and the keys between them.         |

Each stage has a factory that makes it: `files(apps, exclude)`,
`migrations_stage(swappable)`, `state_stage(swappable, operations)` and
`entities(backend, swappable, fields)`. `defaults(options)` builds the pipeline
from them, giving each stage its part of `Options` and the state stage
`Operations::django()`; no stage reads the inputs while it runs. Each stage
checks what it's given as its input is checked before it reads anything.

Compose with `before`, `after`, `replace` and `without`, by stage name. A
composition that names a stage it doesn't have, or has two stages with one name,
fails, naming the stages it has. Make the state stage with operations of your
own; change the state after it, or the entities after `entities`.

## Extending

A project's own operation class, or another library's, is opaque to the
built-in: its migrations' changes are lost. The state stage made with these
operations teaches the reader one: `CreateAuditTrigger('model')` installs a
trigger that records who last changed a row, in the `changed_by` column it adds:

```rust
use projections_extractor_django::{Operation, Operations, STAGE_STATE, defaults, state_stage};

fn audit() -> Operations {
    let mut operations = Operations::django();
    operations.define(
        "shop.migrations.operations.CreateAuditTrigger",
        Operation::new(|state, op| {
            let Some(model) = op.call.arg(0, "model_name").and_then(|model| model.as_str()) else {
                return Ok(());
            };
            op.expand(state, &format!("migrations.AddField({model:?}, 'changed_by', models.TextField(null=True))"))
        }),
    );
    operations
}

fn main() -> std::process::ExitCode {
    projections_extractor_django::main(|options| {
        defaults(options).replace(STAGE_STATE, state_stage(options.swappable.clone(), audit()))
    })
}
```

[`tests/extend.rs`](tests/extend.rs) is the built-in's extension conformance
test: it composes these operations on top of the default and checks that the
column is added at the operation's line, that the operation is no longer opaque,
and that every entity the built-in draws is unchanged.

## Tests

```sh
cargo test -p projections-extractor-django
```

The built-in's output, pinned on its fixtures, is
[`django-migrations`](../django-migrations/README.md#tests)' test.
