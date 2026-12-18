---
description: "The core of efcore-schema, public so a team composes its own EF Core model conventions on top"
---

# EF Core

`projections-extractor-efcore` is the core of the
[`efcore-schema`](../efcore-schema/README.md) built-in, public so a team can
encode its own conventions on top of it rather than fork it. The built-in is
this crate's default composition:

```rust
projections_extractor_efcore::collect(cx, projections_extractor_efcore::defaults())
```

An extension is a custom extractor in Rust: the same composition with passes of
its own, run as an extractor process by `main`:

```rust
fn main() -> std::process::ExitCode {
    projections_extractor_efcore::main(defaults().after(PASS_TABLES, [columns()]))
}
```

It uses the [Rust extractor SDK](../sdk/README.md). Add it from this repository
at the release of the Projections that runs it:

```toml
[dependencies]
projections-extractor-efcore = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
projections-extractor-sdk = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
```

## The core

The [.NET helper](../dotnet-support/README.md) finds the application's
`DbContext` the way `dotnet ef` finds it (or calls an explicit factory), without
starting the application, and reads its design-time model and relational model
by reflection, with the application's own EF Core. Whatever your own conventions
configure (a convention loop in `OnModelCreating`, a `ModelBuilder` extension
method) is already there, because it ran. The helper writes `Facts`:

- `Table`: each table in the relational model's order, with its `name`, `schema`
  and `comment` (`id()` and `label()` are the built-in's), and as EF Core maps
  them:
  - its `Column`s, each with the `data` the built-in draws and the `Mapping` of
    each property it maps: the `entity_type` that declares it, its `property`
    name and `clr_type`, whether it is a `shadow` property (one only the model
    has), its value `converter` and the `provider_clr_type` it stores, the
    `attributes` on its CLR member (`attribute(id)`) and the keys of its EF Core
    `annotations` (`has_annotation(key)`, from `HasAnnotation`);
  - its `Key`s (the primary key and unique keys), `Index`es, `Check` constraints
    and `ForeignKey`s;
  - the `entity_types` mapped to it: more than one for a hierarchy in one table,
    or owned types in their owner's.
- `EntityType`: each entity type, owned ones included, by the name EF Core gives
  it (`Shop.Order`, or an owned type's `Shop.Order.Shipping#Address`). It holds
  its `clr_type` and that type's `TypeFacts` (names, namespace, assembly, base
  types, `implements(id)`, attributes), its `base_type`, its discriminator
  property (`discriminator_property`), whether it is `owned` and its `ownership`
  (the owner and the navigation to it), whether it has a `query_filter`, and its
  annotation keys.

A type's ID is its assembly's simple name and full name
(`Shop:Shop.MoneyConverter`). The convention facts are an allowlist of
structural facts: names and types, never a value an application can set from its
configuration, environment or secrets, such as an annotation's value, a
discriminator value or the constants a query filter captures. An attribute's
arguments are kept: C# requires them to be compile-time constants, so they are
the source's. Reading a convention fact never fails the schema: one this EF Core
doesn't have is empty or null, so the built-in's extraction is the same whatever
the convention facts hold.

`Facts::from_value` reads facts, `build(facts, &passes)` draws an extraction
from them, `collect(cx, passes)` reads them from the application the definition
names, as the built-in does (a pre-exported `inputs.snapshot` is read as it is),
and `main(passes)` runs a composition as an extractor process.

## Passes

A `Pass` is a named step over the `Schema` passes share: the `facts`, the
`graph` drawn so far (`entities` and `relationships`, by ID) and the `metadata`.
`defaults()` is, in order:

| Pass                               | What it does                                                                             |
| ---------------------------------- | ---------------------------------------------------------------------------------------- |
| `tables` (`PASS_TABLES`)           | Draws each table and its columns, each with its `contains` link                          |
| `keys` (`PASS_KEYS`)               | Draws each primary key and unique key, with its `constraint` link and `key-column` links |
| `indexes` (`PASS_INDEXES`)         | Draws each index (its columns, uniqueness, filter and sort orders) and its links         |
| `checks` (`PASS_CHECKS`)           | Draws each check constraint, with its `constraint` link                                  |
| `relations` (`PASS_RELATIONS`)     | Draws each foreign key, a `relation` from its table to the one it references             |
| `limitations` (`PASS_LIMITATIONS`) | Writes what the extraction is not                                                        |

Compose with `before`, `after`, `replace` and `without`, by pass name. A
composition that names a pass it doesn't have fails, naming the passes it has.
Each default pass is a public function too (`tables`, `keys`, `indexes`,
`checks`, `relations`, `limitations`).

The graph draws as the built-in does, so an extension's items read alike:
`Graph::add_entity` draws an entity (an ID drawn already fails), `Graph::link` a
relationship once, `Graph::relationship` one with data, and `Graph::entity`
finds one to change. `table_id`, `column_id`, `part_id` and `edge_id` write the
built-in's IDs, each part a JSON string written as .NET writes one
(`json_string`):

- a table: `table:[<schema>,<name>]`, the schema `null` without one;
- a column: `<table ID>:column:<name>`;
- a primary or unique key: `<table ID>:key:<name>`; an index:
  `<table ID>:index:<name>`; a check constraint: `<table ID>:check:<name>`;
- a foreign key, a relationship: `<table ID>:foreign-key:<name>`;
- any other relationship: `edge:<kind>:[<from>,<to>]`.

Items an extension adds use kinds and ID prefixes of their own, so they never
collide with these.

## Extending

A team's conventions are passes. One after `tables` annotates tables and
columns, or draws items of its own. These are an invented company's: Wrenfield
stores money with a value converter, marks personal data and the team that owns
a table (or a column of another team's) with attributes, marks what its audit
log records with an annotation, adds a shadow `TenantId` to every entity of one
tenant, hides deleted rows with a query filter, and maps owned addresses into
their owner's table:

```rust
use projections_extractor_efcore::{PASS_TABLES, Pass, column_id, defaults};
use serde_json::{Value, json};

const MONEY: &str = "Wrenfield:Wrenfield.Platform.MoneyConverter";
const PERSONAL_DATA: &str = "Wrenfield:Wrenfield.Platform.PersonalDataAttribute";
const TENANT_SCOPED: &str = "Wrenfield:Wrenfield.Platform.ITenantScoped";
const OWNED_BY: &str = "Wrenfield:Wrenfield.Platform.OwnedByAttribute";
const SOFT_DELETED: &str = "Wrenfield:Wrenfield.Platform.ISoftDeleted";
const AUDITED: &str = "Wrenfield:Audited";

/// Marks each money column with what it stores, and each column of personal data with its category.
fn columns() -> Pass {
    Pass::new("columns", |schema| {
        for table in &schema.facts.tables {
            for column in &table.columns {
                let Some(entity) = schema.graph.entity(&column_id(&table.id(), &column.name)) else {
                    continue;
                };
                for mapping in &column.mappings {
                    if mapping.converter.as_deref() == Some(MONEY) {
                        entity["data"]["money"] = json!({"storedAs": mapping.provider_clr_type});
                    }
                    if let Some(personal) = mapping.attribute(PERSONAL_DATA) {
                        entity["data"]["personalData"] = personal.arguments.first().cloned().unwrap_or(Value::Null);
                    }
                    if let Some(owner) = mapping.attribute(OWNED_BY) {
                        entity["data"]["owner"] = owner.arguments.first().cloned().unwrap_or(Value::Null);
                    }
                    if mapping.has_annotation(AUDITED) {
                        entity["data"]["audited"] = json!(true);
                    }
                }
            }
        }
        Ok(())
    })
}

/// Marks each table with its owner, the column that scopes it to a tenant and the filter that hides deleted rows.
fn tables() -> Pass {
    Pass::new("tables", |schema| {
        for table in &schema.facts.tables {
            let types: Vec<_> = (table.entity_types.iter())
                .filter_map(|name| schema.facts.entity_type(name))
                .filter(|entity_type| !entity_type.owned)
                .collect();
            let Some(entity) = schema.graph.entity(&table.id()) else {
                continue;
            };
            if let Some(owner) = types.iter().find_map(|entity_type| entity_type.attribute(OWNED_BY)) {
                entity["data"]["owner"] = owner.arguments.first().cloned().unwrap_or(Value::Null);
            }
            if types.iter().any(|entity_type| entity_type.has_annotation(AUDITED)) {
                entity["data"]["audited"] = json!(true);
            }
            let tenant = (table.columns.iter())
                .find(|column| column.mappings.iter().any(|mapping| mapping.shadow && mapping.property == "TenantId"));
            if let Some(tenant) = tenant.filter(|_| types.iter().any(|entity_type| entity_type.implements(TENANT_SCOPED))) {
                entity["data"]["tenantColumn"] = json!(tenant.name);
            }
            if types.iter().any(|entity_type| entity_type.query_filter && entity_type.implements(SOFT_DELETED)) {
                entity["data"]["softDelete"] = json!(true);
            }
        }
        Ok(())
    })
}

/// Draws each owned type mapped into its owner's table as a component of that table, linked to its columns.
fn components() -> Pass {
    Pass::new("components", |schema| {
        for table in &schema.facts.tables {
            let table_id = table.id();
            for name in &table.entity_types {
                let Some(owned) = schema.facts.entity_type(name).filter(|entity_type| entity_type.owned) else {
                    continue;
                };
                let navigation = owned.ownership.as_ref().and_then(|ownership| ownership.navigation.clone()).unwrap_or_default();
                let id = format!("wrenfield-component:{table_id}:{navigation}");
                schema.graph.add_entity(&id, "component", &navigation, json!({"type": owned.clr_type}))?;
                schema.graph.link("component", &table_id, &id);
                let columns = (table.columns.iter())
                    .filter(|column| column.mappings.iter().any(|mapping| &mapping.entity_type == name && !mapping.shadow));
                for column in columns {
                    schema.graph.link("component-column", &id, &column_id(&table_id, &column.name));
                }
            }
        }
        Ok(())
    })
}

fn main() -> std::process::ExitCode {
    projections_extractor_efcore::main(defaults().after(PASS_TABLES, [columns(), tables(), components()]))
}
```

Every other item is the built-in's, under the same ID, so a comparison with the
built-in's extraction lines up. `tests/extend.rs` is this extension's
conformance test: it composes these passes over the facts the helper wrote for
[`efcore-schema/tests/fixtures/wrenfield`](../efcore-schema/tests/fixtures/wrenfield),
checks what they add and that everything the built-in draws is unchanged, and
that passes are replaced and left out by name, and a composition naming a pass
it lacks fails.

## Tests

`cargo test -p projections-extractor-efcore` runs the conformance test and the
library's own (IDs written as .NET writes them, a column without a type, a
composition naming a missing pass). The facts the conformance test reads are
pinned by `efcore-schema/tests/output.rs`, which builds and runs real
applications (see the
[`efcore-schema` README](../efcore-schema/README.md#validation)).
