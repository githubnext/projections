var builder = DistributedApplication.CreateBuilder(args);

var services = builder.AddContainer("services", "shop/services");
var cache = builder.AddRedis("cache");

builder.AddProject<Projects.Api>("api")?.WithParentRelationship(services);

// Null when the connector is off, so the call is made only on the project it adds otherwise.
builder.AddConnector()?.WithParentRelationship(services);

builder.AddProject<Projects.Worker>("worker")?
    .WithReference(cache)
    .WithParentRelationship(services);

var reports = builder.Configuration.GetValue<bool>("Reports")
    ? builder.AddContainer("reports", "shop/reports")
    : null;
reports?.WaitFor(cache);

// What the source doesn't trace to a resource is still unresolved, however it is called.
gateway?.WaitFor(cache);

builder.Build().Run();
