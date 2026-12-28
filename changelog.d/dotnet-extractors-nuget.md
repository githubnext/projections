---
section: behaviour-changes
---

- **The .NET extractors are NuGet packages now, and their built-in names are deprecated** (#PR). `efcore-schema`, `dotnet-di` and `dotnet-public-api` are `GitHubNext.Projections.Extractors.EfCore`, `.DotnetServices` and `.PublicApi` on NuGet.org: a program of your own references the package and returns its `Run()` (`EfCoreSchema.Run()`, `DotnetDi.Run()`, `DotnetPublicApi.Run()`), a prepare step builds it, and your definition runs it as its extractor command with the same inputs ([from a built-in name](packages/extractors/sdk-dotnet/README.md#from-a-built-in-name)). The built-in names still run in this release, with a warning that names the package, and are removed in the next minor release; `projections explore` lists a .NET project it finds as not proposed, pointing at the package.
