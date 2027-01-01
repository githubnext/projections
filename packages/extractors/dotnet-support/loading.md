# Loading and running the application

The application loads into its own `AssemblyLoadContext`, which chooses between
the copies of an assembly that the application (its `.deps.json` and output
directory), its shared frameworks and the runtime the helper runs on offer by
one rule, **higher version wins**, as the .NET host does when the application
runs: the copy with the highest assembly version loads, and equal versions keep
the runtime's copy, then the application's. An application whose packages are
newer than the runtime's own assemblies, such as OpenTelemetry 1.21 bringing
System.Diagnostics.DiagnosticSource 11 to an application on .NET 8 to 10, so
runs with its own copies. A runtime copy that wins is shared with the helper,
unless it depends, directly or through other runtime assemblies, on an assembly
the application overrides (**shared unless overridden**): the runtime's
System.Net.Http.Json then loads into the application's context too, so it binds
the application's System.Text.Json 11 rather than the runtime's. And **an
assembly only the application provides loads from the application**, for the
helper's own context too. An application whose startup reads the types of every
loaded assembly, as assembly-scanning registration does, reaches the helper's,
which reference only the runtime: the public API reader is never loaded for it.

The application is also the process's entry assembly while its startup runs, as
it is when it runs on its own: `Assembly.GetEntryAssembly()` returns it, not the
helper. The Azure Functions isolated worker, for one, registers the startup
types its source generators add to the application by reading every type of the
entry assembly. This needs a runtime with `Assembly.SetEntryAssembly` (.NET
8.0.8 or later); on an older one the helper stays the entry assembly.

## Conventions

Without `factoryType`/`factoryMethod`, the helper discovers the application the
way `dotnet ef` does. **This runs the application's startup code** (its `Main`,
host builder and `Startup.ConfigureServices`, or a design-time factory), so it
runs the repository's code like any other native collection. Conventions run
from the project directory, with `--applicationName=<assembly name>` as the
host's arguments, in the `Development` environment unless `environment` or a
granted `DOTNET_ENVIRONMENT`/`ASPNETCORE_ENVIRONMENT` says otherwise. The
process's dependency context is the application's `.deps.json`, as `dotnet ef`'s
`--depsfile` makes it, so libraries that find the application's assemblies
through it (such as Serilog's `ReadFrom.Configuration` finding its sinks) work
as they do when the application runs. **In `Development`, default hosts read
your user secrets** (`dotnet user-secrets`, from your user profile), as they do
under `dotnet ef`; set `environment` to another value to avoid that.

The application's host is found on the entry point's type, in this order:

1. `public static IWebHost BuildWebHost(string[] args)` (EF Core only; the host
   is already built, so `dotnet-di` cannot read its service collection);
2. `public static IWebHostBuilder CreateWebHostBuilder(string[] args)`;
3. `public static IHostBuilder CreateHostBuilder(string[] args)`;
4. otherwise the entry point itself (minimal hosting, such as
   `WebApplication.CreateBuilder` or `Host.CreateApplicationBuilder`), which
   runs until its host reports the `HostBuilding`/`HostBuilt` diagnostic events
   and is then stopped with `HostAbortedException`.

**A host is never started.** `dotnet-di` appends a final `ConfigureServices`
callback and captures the complete `IServiceCollection` (including host defaults
and, for `CreateWebHostBuilder`, everything `Startup.ConfigureServices`
registered), then stops the build before any service provider exists. An entry
point that fails to build a host is an error; configure an explicit factory
instead.

`efcore-schema` chooses the `DbContext` like `dotnet ef`, in this order:

1. an `IDesignTimeDbContextFactory<TContext>` in the application or the projects
   it references; **no host is built** when one applies;
2. a context registered in the built (never started) host, for example with
   `AddDbContext`, resolved from a service scope;
3. a `DbContext` type with a public parameterless constructor.

At each step, `context` selects among several candidates; more than one
candidate without `context` is an error, and a step without a match falls
through to the next.

## Application adapter contract

An explicit adapter chooses exactly one public static method by `factoryType`
(reflection full name) and `factoryMethod`. Supported signatures take no
arguments or one `System.Text.Json.JsonElement` containing the **entire
ExtractorRequest**. The result may also be wrapped in `Task<T>`. Factories run
with the repository root as the working directory and the environment unchanged.

```csharp
public static class ProjectionAdapter
{
    public static IServiceCollection Services(JsonElement input)
    {
        var builder = WebApplication.CreateBuilder();
        // Call the same registration function that production startup uses.
        Startup.ConfigureServices(builder.Services, builder.Configuration);
        return builder.Services;
    }

    public static DbContext Database(JsonElement input)
    {
        // Configure the real provider and mappings, but do not start the server,
        // apply migrations, or connect to a database merely to inspect the model.
        return new AppDbContext(CreateProjectionOptions(input));
    }
}
```

The adapter must return the collection **after all relevant registrations and
replacements**, including host/framework additions if those matter to the
projection. Returned contexts are disposed after reading their design-time
model. Returned `IModel` values must retain relational/design-time metadata,
e.g. `context.GetService<IDesignTimeModel>().Model`; a trimmed runtime model may
lack index/check-constraint metadata and fail rather than silently inventing it.
Factories themselves are invoked; DI descriptor implementation factories are
**not** invoked, and instances are not constructed to infer relationships.

Adapters that use ASP.NET Core or another shared framework need a
`.runtimeconfig.json` naming it (executables have one; class libraries can set
`GenerateRuntimeConfigurationFiles=true`), so the helper loads the framework's
assemblies, including its dependency injection, from the installed framework.
