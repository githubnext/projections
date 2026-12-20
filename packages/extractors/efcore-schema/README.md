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

It requires the **.NET 10 runtime** beside the repository's SDK: its program,
which composes the library's `EfCoreSchema.Defaults()`, runs on it, while the
helper and the application still run on the .NET the repository selects (8 or
newer). Without it, it fails with a report that names the requirement. A
pre-exported `inputs.snapshot` needs neither.

## Extending

The built-in is a thin composition of
[`GitHubNext.Projections.Extractors.EfCore`](../sdk-dotnet/GitHubNext.Projections.Extractors.EfCore/README.md):
`EfCoreSchema.ReadModel` reads the application's EF Core model with the .NET
helper, and `EfCoreSchema.Defaults()` draw the extraction from it. A team's
conventions are stages composed on top, in a program of their own that calls
`EfCoreSchema.Main(stages)`; that README has an example.

Before this library, the helper drew the built-in itself, and no library was
published for it (a Rust one was proposed and held, never shipped). The
extraction is the same.
