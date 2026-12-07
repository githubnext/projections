var builder = DistributedApplication.CreateBuilder(args);

#if (UsePostgres)
var database = builder.AddPostgres("dbserver")
    .AddDatabase("TemplateDb");
#elif (UseSqlServer)
var database = builder.AddSqlServer("dbserver")
    .AddDatabase("TemplateDb");
#endif

var api = builder.AddProject<Projects.Api>("api")
    .WithReference(database)
    .WaitFor(database)
#if (UseRedis)
    .WithReference(builder.AddRedis("cache"))
#endif
    .WithExternalHttpEndpoints();

builder.AddJavaScriptApp("frontend", "../ClientApp")
    .WithReference(api);

#if UseTelemetry
builder.AddContainer("collector", "otel/opentelemetry-collector");
#else
builder.AddContainer("no-collector", "busybox");
#endif

#if Optimized
builder.AddContainer("profiler", "profiler");
#endif

#if false
This branch isn't C#: "an unterminated string
builder.AddContainer("never", "busybox");
#endif

builder.Build().Run();
