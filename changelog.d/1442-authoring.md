---
section: authoring
---

- **Add your team's EF Core conventions to `efcore-schema`** (#1442). It's built from its public C# library, `GitHubNext.Projections.Extractors.EfCore`: `ReadModel` reads the application's EF Core model (its tables, columns, keys, indexes, check constraints, foreign keys, and the entity types and properties that map to them), and `EfCoreSchema.Defaults()` are named stages that draw it. A convention is a stage of your own, composed on top in a small C# program; see [Extending](packages/extractors/sdk-dotnet/GitHubNext.Projections.Extractors.EfCore/README.md#extending).
