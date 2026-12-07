using Catalogs.AppHost.Configuration;
using Catalogs.AppHost.Resources;

var builder = DistributedApplication.CreateBuilder(args);

var tools = builder.AddGroup("tools");
var servers = builder.AddGroup("services");

var vault = builder.ConfigureDatabase();
var mail = builder.AddContainer("mail", "mailhog/mailhog");
var services = builder.ConfigureServices(vault, mail, servers);

builder.ConfigureSeeder().WithParentRelationship(tools);
builder.AddProject<Projects.Web>("web").WithReference(services[Service.Api]);

builder.Build().Run();
