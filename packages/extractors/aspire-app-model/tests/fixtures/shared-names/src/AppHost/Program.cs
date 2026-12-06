using Shop.Shared;
using static Shop.Shared.Services;

var builder = DistributedApplication.CreateBuilder(args);

var server = builder.AddPostgres(Services.DatabaseServer);
var database = server.AddDatabase(Services.Database);

var api = builder.AddProject<Projects.Web>(Services.WebApi)
    .WithReference(database)
    .WaitFor(database);

// Named by its directory rather than its Projects type.
builder.AddProject(Shop.Shared.Services.Worker, "../Worker/")
    .WithReference(api);

builder.AddJavaScriptApp(WebFrontend, "../Web/ClientApp")
    .WithReference(api)
    .WaitFor(api);

// No project declares Names: the name stays unresolved.
builder.AddRedis(Names.Cache);

// Helpers that other files of this project declare.
var messaging = builder.AddMessaging();
builder.ConfigureWorkers(api, messaging);

builder.Build().Run();
