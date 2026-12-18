---
description: "A DbContext's EF Core model as a schema (efcore-schema)"
---

# EF Core schema — `efcore-schema`

Effective EF Core model. Usually it needs only `inputs.project` (and
`inputs.context` when there are several contexts): the `DbContext` is found the
way `dotnet ef` finds it, from an `IDesignTimeDbContextFactory<T>` first, else
from the application's built but never started host, else from a parameterless
constructor. This runs application startup code (in the `Development`
environment by default, where hosts can read your user secrets), so it requires
`--trust`; an explicit factory overrides the convention. EF Core itself is the
application's own version, read by reflection. This extractor shares the .NET
helper, configuration, application adapter contract and validation described in
[.NET support](../dotnet-support/README.md).

The extractor is the default composition of the public
[`efcore`](../efcore/README.md) library: the helper writes the facts of the EF
Core model, and the library's passes draw the `database/v0` extraction from
them.

## Extending

The built-in draws what EF Core maps. A team's own conventions are often where a
change's meaning is: a value converter that stores a `Money` as its minor units,
a shadow `TenantId` a convention adds to every entity of one tenant, a
soft-delete query filter, an owned `Address` whose columns are part of its
owner's table, or an attribute that names the team that owns a table. EF Core
maps those like any other property, so the built-in draws their columns, but it
can't know what they mean.

Encode the convention as a pass of your own. The helper records the facts
conventions are made of: the properties each column maps (the entity type that
declares it, its CLR type, whether it is a shadow property, its value converter,
the attributes on its CLR member and its annotation keys), and each entity type
(its CLR type's interfaces and attributes, its base type and discriminator
property, its owner and the navigation to it, whether it has a query filter and
its annotation keys). They are structural: names and types, never a value the
application can take from its configuration, environment or secrets (an
attribute's arguments are compile-time constants of the source). A pass reads
them without running the application again. The extension is a custom extractor:
a small Rust program that runs the library's `main` with the default composition
and your pass. It draws every item the built-in draws, under the same IDs, plus
what your pass adds:

```rust
use projections_extractor_efcore::{PASS_TABLES, Pass, column_id, defaults};
use serde_json::json;

fn main() -> std::process::ExitCode {
    let conventions = Pass::new("conventions", |schema| {
        for table in &schema.facts.tables {
            for column in &table.columns {
                let Some(entity) = schema.graph.entity(&column_id(&table.id(), &column.name)) else {
                    continue;
                };
                for mapping in &column.mappings {
                    // `HasConversion<MoneyConverter>()`: an amount stored as its minor units.
                    if mapping.converter.as_deref() == Some("Shop:Shop.MoneyConverter") {
                        entity["data"]["money"] = json!({"storedAs": mapping.provider_clr_type});
                    }
                    // `[PersonalData("contact")]` on the property.
                    if let Some(personal) = mapping.attribute("Shop:Shop.PersonalDataAttribute") {
                        entity["data"]["personalData"] = json!(personal.arguments.first());
                    }
                }
            }
        }
        Ok(())
    });
    projections_extractor_efcore::main(defaults().after(PASS_TABLES, [conventions]))
}
```

```json
{
  "id": "schema",
  "extractor": {
    "command": ["cargo", "run", "--quiet", "--manifest-path", "tools/schema/Cargo.toml"],
    "sources": ["tools/schema"]
  },
  "renderer": "database",
  "inputs": { "project": "src/Shop/Shop.csproj" },
  "execution": { "timeoutMs": 300000, "environment": ["HOME", "DOTNET_ROOT", "NUGET_PACKAGES"] }
}
```

The [`efcore` README](../efcore/README.md) describes the facts, the passes and
the drawing utilities, and the complete example its extension conformance test
runs: money columns, personal data, owners, audited tables and columns, tenant
scoping, soft deletes and owned types drawn as components of their owner's
table.

## Validation

`tests/output.rs` pins what the built-in writes for each fixture and input, byte
for byte, in `tests/fixtures/goldens`: the extraction or failure, and the
diagnostics. It builds and runs real applications, so it runs only when the
native .NET suites are selected (`PROJECTIONS_NATIVE_DOTNET=1` or
`PROJECTIONS_NATIVE_TESTS=1`), on the .NET 8 runtime as CI runs it, and it pins
the facts the `efcore` library's conformance test reads. Set
`PROJECTIONS_UPDATE_GOLDEN=1` to accept a change.
