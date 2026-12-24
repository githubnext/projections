---
section: authoring
---

- **Every release attaches the .NET extractor SDK's NuGet packages** (#PR). `GitHubNext.Projections.Extractor`, `.Extractor.Testing`, `.Extractors.DotnetServices` and `.Extractors.EfCore` are packed deterministically at the release's version and attached as `GitHubNext.Projections.<name>.<version>.nupkg`, each with a `.sha256` and the release's attestation, after installing from a local folder source. They aren't on NuGet.org yet: add the downloaded packages as a local folder source to build a local extractor or a stage of your own on a .NET library. The CLI still bundles `dotnet-di` and `efcore-schema`, and no definition changes. See [installing](packages/extractors/sdk-dotnet/README.md#installing).
