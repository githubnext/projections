---
section: behaviour-changes
---

- **`projections doctor` fails a .NET projection whose SDK isn't there** (#418). A projection using `dotnet-di`, `dotnet-public-api`, `efcore-schema` or `nuget-dependencies` (other than from a snapshot or restored assets) now gets a failing `.NET SDK` item when `dotnet` isn't on `PATH` or `inputs.dotnet` doesn't exist. One that builds or restores a project also fails when no installed SDK satisfies the `global.json` that its project's directory, or a project file's, resolves. Install the SDK the item names, or change `global.json`.
