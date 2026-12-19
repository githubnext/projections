---
description: .NET service registrations and their graph (dotnet-di)
---

# .NET dependency injection — `dotnet-di`

Executed .NET service registrations and the constructor graph they compose.
Usually it needs only `inputs.project`: the application's host is found the way
`dotnet ef` finds it (`CreateHostBuilder`, `CreateWebHostBuilder` or minimal
hosting, including an isolated-worker Azure Functions app's
`FunctionsApplication.CreateBuilder`) and its complete service collection is
captured while the host is built, without starting it. This runs application
startup code (in the `Development` environment by default, where hosts can read
your user secrets), so it requires `--trust`; an explicit factory overrides the
convention. Dependency injection itself is the application's own version, read
by reflection. This extractor shares the .NET helper, configuration, application
adapter contract and validation described in
[.NET support](../dotnet-support/README.md).

## Extending

The built-in draws what the container holds. A convention of your own, such as
the modules your assembly scanning reads from an attribute, or the services a
factory your `AddAcme…()` extension method registers resolves, is a stage of
your own composed on top of the built-in. Everything it extracts is the public
[`dotnet-services`](../dotnet-services/README.md) library: the helper reads the
service collection's facts (each registration, and each type's interfaces,
attributes and constructors), and named stages (`dotnet-di/registrations`,
`dotnet-di/implementations`, `dotnet-di/dependencies`, `dotnet-di/limitations`)
draw the extraction from them. The extension is a custom extractor: a small Rust
program that runs the library's `main` with the default composition and your
stages. It draws every item the built-in draws, under the same IDs, plus your
own:

```rust
use projections_extractor_dotnet_services::{STAGE_DEPENDENCIES, Stage, defaults};

fn main() -> std::process::ExitCode {
    let modules = Stage::new("modules", |collection| {
        // Read your convention from collection.facts; draw with collection.add_entity, link and derive.
        Ok(())
    });
    projections_extractor_dotnet_services::main(defaults().after(STAGE_DEPENDENCIES, [modules]))
}
```

The [`dotnet-services` README](../dotnet-services/README.md#extending) describes
the facts, the stages and the utilities that draw as the built-in does, and the
complete example its extension conformance test runs.

## Tests

`tests/output.rs` pins the extraction (or failure) and the diagnostics the
built-in writes for each fixture and input in `tests/fixtures/goldens`, byte for
byte, and the facts the `dotnet-services` conformance test reads. It builds and
runs the fixtures' applications, so it runs only with the native .NET suites
selected, and with the .NET 8 runtime, which CI installs, beside any .NET SDK.
It runs the helper on the oldest installed runtime it supports
(`DOTNET_ROLL_FORWARD=Major`), so what the hosts' frameworks register is .NET
8's whichever later runtimes are installed:

```sh
PROJECTIONS_NATIVE_DOTNET=1 cargo test -p projections-extractor-dotnet-di --test output
```

The fixtures' packages are restored once from `PROJECTIONS_NUGET_SOURCE`
(default the package feed proxy CI uses); extraction then restores only from
that cache. `PROJECTIONS_UPDATE_GOLDEN=1` rewrites the goldens, for example when
a .NET release changes what its frameworks register.
