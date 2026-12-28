---
id: '0104'
title: "The .NET extractors are NuGet packages a team references, not built-ins"
status: accepted
date: 2026-12-28
kind: decision
supersedes: ['0036']
superseded_by: []
keywords:
  - .NET
  - dotnet
  - C#
  - NuGet
  - NuGet.org
  - package
  - PackageReference
  - efcore-schema
  - dotnet-di
  - dotnet-public-api
  - GitHubNext.Projections.Extractors.EfCore
  - GitHubNext.Projections.Extractors.DotnetServices
  - GitHubNext.Projections.Extractors.PublicApi
  - custom extractor
  - program
  - Run()
  - deprecated
  - bridge
  - helpers/dotnet-programs
paths:
  - "packages/extractors/dotnet-support/**"
  - "packages/extractors/efcore-schema/**"
  - "packages/extractors/dotnet-di/**"
  - "packages/extractors/dotnet-public-api/**"
  - "packages/extractors/sdk-dotnet/**"
  - packages/extractors/catalog/deprecated.json
links:
  - .decisions/0036-dotnet-extractors-bundled-until-nuget.md
  - .decisions/0018-integrations-as-extractors.md
  - .decisions/0103-moved-built-ins-deprecated-for-one-minor.md
  - packages/extractors/sdk-dotnet/README.md
  - docs/maintainers/nuget-publishing.md
  - "https://github.com/githubnext/projections/issues/1787"
---

# The .NET extractors are NuGet packages a team references, not built-ins

## Decision

`efcore-schema`, `dotnet-di` and `dotnet-public-api` are NuGet packages
(`GitHubNext.Projections.Extractors.EfCore`, `.DotnetServices` and `.PublicApi`)
that a team references from a program of its own, which returns the library's
`Run()` and runs as a custom extractor
([0018](0018-integrations-as-extractors.md)). The CLI bundles no .NET extractor:
their built-in names are deprecated and removed as
[0103](0103-moved-built-ins-deprecated-for-one-minor.md) says, and the bridge
that ran them goes with them. This supersedes
[0036](0036-dotnet-extractors-bundled-until-nuget.md), whose interim ended when
the packages published to NuGet.org.

## Why

The interim existed only because there was no registry to publish to. With the
packages on NuGet.org, the team's own project pins the extractor's version in
its lock file, beside the stages it composes, and a team that customizes one
already has the program a stage needs. Bundling them too would keep two ways to
run each extractor, and a Rust crate and embedded program for every C# one.

## Implications

- A definition runs the team's program as its extractor command, built ahead of
  extraction by a prepare step, with the inputs and environment the built-in
  took
  ([from a built-in name](../packages/extractors/sdk-dotnet/README.md#from-a-built-in-name)).
  It names the renderer, and for `dotnet-public-api` the comparator, that the
  built-in gave it by default.
- The packages version in lockstep with the CLI until extractors version apart
  from it, so a team references the version of the CLI that runs its program.
- While the names are deprecated, explore lists a .NET project it finds as not
  proposed, pointing at the package, and the CLI warns when a definition runs
  one. Removing them deletes `dotnet-support`'s `program`, the CLI's
  `helpers/dotnet-programs` and the three crates.

## Rejected alternatives

- Keeping them bundled after NuGet.org publishing: two ways to run each
  extractor, and the CLI carries .NET programs whose versions the team can't
  pin.
- Mapping each built-in name to its package: the CLI would have to find, build
  and run a package the team's project references, which is the team's program's
  job.
