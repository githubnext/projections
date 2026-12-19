---
section: fixes
---

- **`dotnet-di` reads isolated-worker Azure Functions apps**. The .NET helper was the process's entry assembly while the application's startup ran, so the Functions worker, which registers the startup types its source generators add by reading every type of the entry assembly, read the helper's instead and failed with a `ReflectionTypeLoadException` for `Microsoft.CodeAnalysis` 4.8 in an app without Roslyn of its own. The application is now the entry assembly while its startup runs, as it is when it runs on its own (on .NET 8.0.8 or later), so its function metadata provider and executor are registered too. `efcore-schema` loads applications the same way. Thanks to @MWG-Logan for the report.
