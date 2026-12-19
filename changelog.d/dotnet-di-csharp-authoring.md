---
section: authoring
---

- **Add your team's dependency injection conventions to `dotnet-di` in C#** (#dotnet-di-csharp). It's built from its public C# library, `GitHubNext.Projections.Extractors.DotnetServices`: `ReadModel` reads the application's executed service collection (each registration, and each service and implementation type's interfaces, attributes and constructors), and `DotnetDi.Defaults` are named stages that draw the services, registrations and constructor graph. A convention is a stage of your own, composed on top in a small C# program; see [Extending](packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractors.DotnetServices/README.md#extending).
