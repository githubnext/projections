# Host convention fixtures

Applications without a Projections adapter, discovered the way `dotnet ef` does:

* `GenericHost`: `Program.CreateHostBuilder(string[])` with two registered contexts.
* `WebHost`: `Program.CreateWebHostBuilder(string[])` with a `Startup` class, and an
  `IDesignTimeDbContextFactory<T>` that takes precedence for EF Core.
* `MinimalHost`: top-level statements with `WebApplication.CreateBuilder`, stopped
  while building its host. Its catch-all handler must not hide the stop. Its
  Serilog logging is configured from `appsettings.json` without `Serilog:Using`,
  so its sinks are found through the application's dependency context.
* `TelemetryHost`: minimal hosting on .NET 8 whose packages are newer than the .NET 8 shared
  framework's copies: OpenTelemetry 1.21 brings System.Diagnostics.DiagnosticSource 11, and
  System.Text.Json 11 supplies the `JsonElement` of its explicit `Adapter`, whose
  `Posted` passes its options to the runtime's System.Net.Http.Json.
* `RoslynHost`: minimal hosting whose Microsoft.CodeAnalysis 4.8 only the application provides.
  Its startup registers the syntax walkers of every loaded assembly, so it reads the types of the
  Projections helper too.
* `ScanningHost`: minimal hosting without Roslyn whose startup registers the plugins of every
  loaded assembly, the Projections helper's among them, so none of its types may reference Roslyn.
* `FunctionsHost`: an isolated-worker Azure Functions app without Roslyn of its own. The worker
  registers the `IAutoConfigureStartup` types its source generators add to the application by
  reading every type of the entry assembly, which must be the application, not the helper. Its
  build restores and builds the worker's generated `WorkerExtensions` project, so the tests prime
  its packages with a build.
* `ConfiguredHost`: minimal hosting that throws while building its host unless `IdentityUrl` is
  configured, as eShop's WebApp does, and registers by `Mode`, which its `appsettings.json` sets:
  `inputs.appConfiguration` supplies `IdentityUrl`, and its `Mode` loses to the application's.
* `EfCore6Host`: EF Core 6, the oldest version `efcore-schema` supports, through a design-time
  factory. Its indexes predate `ITableIndex.IsDescending` (EF Core 7).
* `EfCore5Host`: EF Core 5, which `efcore-schema` doesn't support, through a design-time
  factory: it fails saying so before its model is read.

Each writes a marker file if its host ever starts; tests assert that none does.
