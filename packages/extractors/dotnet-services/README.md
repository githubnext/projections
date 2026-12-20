---
description: "The core of dotnet-di, public so a team composes its own dependency injection conventions on top"
---

# .NET services

`projections-extractor-dotnet-services` is the core of the
[`dotnet-di`](../dotnet-di/README.md) built-in, public so a team can encode its
own dependency injection conventions on top of it rather than fork it. The
built-in is this crate's default composition:

```rust
projections_extractor_dotnet_services::collect(cx, defaults())
```

An extension is a custom extractor in Rust: the same composition with stages of
its own, run as an extractor process by `main`:

```rust
fn main() -> std::process::ExitCode {
    projections_extractor_dotnet_services::main(defaults().after(STAGE_DEPENDENCIES, [modules()]))
}
```

It uses the [Rust extractor SDK](../sdk/README.md). Add it from this repository
at the release of the Projections that runs it:

```toml
[dependencies]
projections-extractor-dotnet-services = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
projections-extractor-sdk = { git = "https://github.com/githubnext/projections", tag = "v<version>" }
serde_json = "1"
```

## The core

The [.NET helper](../dotnet-support/loading.md) builds the application's host
the way `dotnet ef` finds it (or calls an explicit factory), without starting
it, and reads its complete `IServiceCollection` by reflection, with the
application's own `Microsoft.Extensions.DependencyInjection`. Whatever your own
conventions register (an `AddAcme…()` extension method, assembly scanning) is
already there, because it ran. The helper writes `Facts`:

- `Registration`: each registration in the collection's order. It holds its
  `service` type, its `lifetime`, its key (`key`, the stable identity, `None`
  when the key has none, such as an object compared by reference, and
  `key_label`, how C# writes it), and what it binds the service to
  (`binding()`): an implementation type, an instance of a type, or a `Factory`,
  named by its source (`binds`, `shown`), never by a name the compiler makes up.
- `TypeFacts`: each service and implementation type, by ID
  (`Assembly:Namespace.Type`). It holds the type's `label` and `name`, its
  `namespace` and `assembly`, its `base_types` and `interfaces`
  (`implements(id)`, `arguments_of(id)` for a generic interface), the
  `attributes` declared on it (`attribute(id)`, with constructor and named
  arguments, read without running them), and, for a closed type that a type
  registration binds, its public `constructors` and what each `Parameter` asks
  for.

`Facts::from_value` reads them, and `build(facts, inputs, &pipeline)` runs the
pipeline over them. `collect(cx, pipeline)` reads them from the application the
definition names, as the built-in does: a pre-exported snapshot
(`inputs.snapshot`) is the extraction as it is, and a revision without the
project, assembly or snapshot named has an empty one. `requires_trust`,
`app_configuration` and `host_setting` check the inputs as the built-in does.

## Stages

A `Stage` is a named step over the `Collection` stages share: the `facts`, the
definition's `inputs` (so a stage reads inputs of its own), the `registered`
registrations drawn so far, and the extraction's `entities`, `relationships` and
`metadata`. `defaults()` is, in order:

| Stage                       | What it draws                                                                                                                                                                           |
| --------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `dotnet-di/registrations`   | Each registration, the service it registers (the first time) and the service's `registration` link to it, whose `ordinal` is its place among the service's registrations.               |
| `dotnet-di/implementations` | The implementation type each type or instance registration binds its service to, and the registration's `implements` link to it.                                                        |
| `dotnet-di/dependencies`    | Each dependency of a constructed implementation (`dependsOn`, derived): the container's own constructor selection over the services drawn so far, and those it can't construct, listed. |
| `dotnet-di/limitations`     | `metadata.limitations`: what the extraction always leaves out.                                                                                                                          |

Compose with `before`, `after`, `replace` and `without`, by stage name. A
composition that names a stage it doesn't have, or has two stages with one name,
fails, naming the stages it has.

The `Collection` draws as the built-in does, so an extension's items read alike:
`register(registration)` (`Registration::of_type`, `of_factory`, `with_key`),
`implementation(registration, type)`, `add_entity`, `link` and `derive` (a
relationship derived by the container's rules), `entity(id)` to change one and
`remove(id)` with its relationships. `dependency(parameter)` and
`constructor(type)` resolve as the container does, over the services drawn so
far: a registration a stage adds before `dependencies` serves constructors as
the collection's own do. `service_id`, `implementation_id` and `edge_id` write
the built-in's IDs. Items an extension adds use an ID prefix of its own, never
the built-in's (`service:`, `implementation:`, and `edge:` for relationships).

## Extending

A team's conventions are stages of its own. Fernhollow, an invented company,
registers its message handlers by scanning an assembly, as Scrutor does, and
each handler declares its module with `[Module("Billing")]`. Its
`AddFernhollowClient<T>()` registers a typed client through a factory, which the
container can't see into, though the team knows it creates each client over the
shared `IChannel`. These stages draw each module, with the registrations it
provides, and each client factory's dependency on the channel:

```rust
use projections_extractor_dotnet_services::{
    Binding, DEPENDS_ON, IMPLEMENTATION, IMPLEMENTS, STAGE_DEPENDENCIES, Stage, defaults, service_id,
};
use serde_json::{Value, json};

const MODULE: &str = "Fernhollow:Fernhollow.Platform.ModuleAttribute";
const CLIENT: &str = "Fernhollow:Fernhollow.Platform.FernhollowServiceCollectionExtensions::AddFernhollowClient<";

fn modules() -> Stage {
    Stage::new("fernhollow-modules", |collection| {
        let mut provided = vec![];
        for registered in &collection.registered {
            let Some(Binding::Type(implementation)) = registered.registration.binding() else {
                continue;
            };
            let module = collection.facts.type_facts(implementation).and_then(|facts| facts.attribute(MODULE));
            if let Some(name) = module.and_then(|module| module.arguments.first()).and_then(Value::as_str) {
                provided.push((name.to_owned(), registered.id.clone()));
            }
        }
        for (name, registration) in provided {
            let module = format!("fernhollow-module:{name}");
            collection.add_entity(&module, "module", &name, json!({}));
            collection.link("provides", &module, &registration, json!({}));
        }
        Ok(())
    })
}

fn clients() -> Stage {
    Stage::new("fernhollow-clients", |collection| {
        let factories: Vec<(String, String)> = collection
            .registered
            .iter()
            .filter_map(|registered| match registered.registration.binding()? {
                Binding::Factory(factory) if factory.binds.starts_with(CLIENT) => Some((registered.id.clone(), factory.shown.clone())),
                _ => None,
            })
            .collect();
        let channel = service_id("Fernhollow:Fernhollow.Platform.IChannel", "unkeyed");
        for (registration, shown) in factories {
            let factory = format!("fernhollow-client:{registration}");
            collection.add_entity(&factory, IMPLEMENTATION, &shown, json!({"factory": shown}));
            collection.link(IMPLEMENTS, &registration, &factory, json!({}));
            let data = json!({"parameter": "channel", "injection": "factory", "collection": false, "optional": false});
            collection.derive(DEPENDS_ON, &factory, &channel, "channel", data);
        }
        Ok(())
    })
}

fn main() -> std::process::ExitCode {
    projections_extractor_dotnet_services::main(defaults().after(STAGE_DEPENDENCIES, [modules(), clients()]))
}
```

The definition runs it as a custom extractor, with the built-in's inputs and the
variables its builds need:

```json
{
  "id": "services",
  "extractor": {
    "command": ["cargo", "run", "--quiet", "--manifest-path", "tools/services/Cargo.toml"],
    "sources": ["tools/services"]
  },
  "inputs": { "project": "src/Fernhollow/Fernhollow.csproj" },
  "execution": { "environment": ["HOME", "USERPROFILE", "DOTNET_ROOT", "NUGET_PACKAGES"] },
  "renderer": "dependency-injection"
}
```

It runs the application, so it requires `--trust`, as the built-in does. It runs
the same prebuilt helper too: Cargo's checkout of this repository has its
source, so publish it there once with the .NET 8 SDK
(`node packages/extractors/dotnet-support/scripts/publish.mjs` in that checkout;
the error that reports it missing names the path), or give the extension's
`Context` the directory of the helpers of a Projections distribution with
`with_helpers` and run it with `projections_extractor_sdk::serve`.

[`tests/extend.rs`](tests/extend.rs) is the built-in's extension conformance
test: it composes these conventions on top of the default over the facts the
helper reads from [`tests/fixtures/fernhollow`](tests/fixtures/fernhollow), and
checks that every item the built-in draws is there, unchanged.

## Tests

```sh
cargo test -p projections-extractor-dotnet-services
```

The facts of the Fernhollow fixture, and the built-in's output on every fixture,
are pinned by [`dotnet-di`](../dotnet-di/README.md#tests)' native test.
