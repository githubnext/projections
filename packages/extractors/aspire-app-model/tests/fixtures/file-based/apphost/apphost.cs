#:sdk Aspire.AppHost.Sdk@13.0.0
#:package Aspire.Hosting.Redis@13.0.0
#:project ../api/Api.csproj

var builder = DistributedApplication.CreateBuilder(args);

var cache = builder.AddRedis("cache");
builder.AddProject<Projects.Api>("api")
    .WithReference(cache);

builder.Build().Run();
