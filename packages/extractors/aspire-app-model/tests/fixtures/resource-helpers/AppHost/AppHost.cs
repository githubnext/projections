using Shop.AppHost.Configuration;
using Shop.AppHost.Resources;

var builder = DistributedApplication.CreateBuilder(args);
var tools = builder.AddResourceGroup("tools");
var backing = builder.AddResourceGroup("backing-services");
var services = builder.AddResourceGroup("services");

var databases = builder.ConfigureDatabases(backing);
var cache = builder.ConfigureCache().WithParentRelationship(backing);
var mail = builder.ConfigureMail().WithParentRelationship(backing);
var storage = builder.ConfigureStorage(tools);
var apps = builder.ConfigureServices(databases, cache, mail, storage, services);

builder.ConfigureFrontend(apps.Api);

// Declared by a package, not this project: what it adds can't be read.
builder.ConfigureTelemetry();

builder.Build().Run();
