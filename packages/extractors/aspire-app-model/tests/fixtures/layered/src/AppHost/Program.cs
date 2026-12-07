using Layered.Shared;

var builder = DistributedApplication.CreateBuilder(args);

builder.AddAzureContainerAppEnvironment("aca-env");

#if (UsePostgreSQL)
var databaseServer = builder
    .AddAzurePostgresFlexibleServer(Services.DatabaseServer)
    .RunAsContainer(container =>
        container.WithLifetime(ContainerLifetime.Persistent))
    .AddDatabase(Services.Database);
#else
var databaseServer = builder
    .AddSqlite(Services.Database);
#endif

var cache = builder.AddRedis(Infrastructure.Cache);

var web = builder.AddProject<Projects.Web>(Services.WebApi)
    .WithReference(databaseServer)
    .WaitFor(databaseServer)
    .WithReference(cache)
    .WithExternalHttpEndpoints()
    .WithAspNetCoreEnvironment();

if (builder.ExecutionContext.IsRunMode)
{
    builder.AddJavaScriptApp(Services.WebFrontend, "./../Web/ClientApp")
        .WithReference(web)
        .WaitFor(web);
}

builder.Build().Run();
