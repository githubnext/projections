---
section: behaviour-changes
---

- **`projections doctor` fails a .NET projection whose SDK isn't there** (#418). A projection using `dotnet-di`, `dotnet-public-api`, `efcore-schema` or `nuget-dependencies` (other than from a snapshot), or an extractor command that runs `dotnet`, now gets a failing `.NET SDK` item when `dotnet` isn't on `PATH` (or `inputs.dotnet` doesn't exist), or when no installed SDK satisfies the nearest `global.json`. Install the SDK the item names, or change `global.json`.
