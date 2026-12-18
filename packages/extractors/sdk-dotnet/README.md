---
description: The .NET extractor SDK (net10.0, the base class library alone), its tests and, as they land, its libraries
---

# The .NET extractor SDK

`GitHubNext.Projections.Extractor`, the extractor SDK for .NET, is being built
in phases
([the plan](../../../docs/design/proposals/extractor-sdks.md#phase-1-the-net-sdk-and-its-libraries)).
It targets `net10.0` and depends on the base class library alone; its tests use
xUnit.

So far it holds what `tools/sdkgen` generates from the SDK contract
([`contract.json`](../../schemas/fixtures/sdk/contract.json)) and the published
schemas into `GitHubNext.Projections.Extractor/Contract/` and
`GitHubNext.Projections.Extractor/Schema/` (don't edit them;
`tools fix --only sdkgen` regenerates them):

- the contract's constants (`Contract.MaxWarnings`) and shared messages;
- the protocol's messages (`Request`, `Extraction`, `Entity`, …), which read a
  newer runner's request and write back what they read, and per domain schema
  each kind's data with a factory (`Database.Column(id, label, data)`);
- the [facts](../../../docs/contracts/facts.md) envelope and the shared fact
  kinds, which `Facts.Read` types, keeping every kind it doesn't know.

## Building and testing

`global.json` pins the .NET SDK this directory builds with; packages restore
through the repository's `nuget.config`.

```sh
tools test packages/extractors/sdk-dotnet       # dotnet test of GitHubNext.Projections.slnx
tools check --only dotnet                       # dotnet format --verify-no-changes, and a build with warnings as errors
tools fix --only dotnet-format                  # dotnet format
```

Every project builds with warnings as errors and enforces the code style in
`.editorconfig`, so a build fails on what `dotnet format` would change. Restores
are locked: after changing a package version in `Directory.Packages.props`, run
`dotnet restore --force-evaluate` to update each `packages.lock.json`.
