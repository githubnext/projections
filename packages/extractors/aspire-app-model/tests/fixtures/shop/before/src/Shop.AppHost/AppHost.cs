var builder = DistributedApplication.CreateBuilder(args);

var postgresPassword = builder.AddParameter("postgres-password", secret: true);
var postgres = builder.AddPostgres("postgres", password: postgresPassword)
    .WithDataVolume();
var catalogDb = postgres.AddDatabase("catalogdb");

var cache = builder.AddRedis("cache");

var catalog = builder.AddProject<Projects.Shop_Catalog_Api>("catalog-api")
    .WithReference(catalogDb)
    .WaitFor(catalogDb)
    .WithReference(cache);

var basket = builder.AddProject<Projects.Shop_Basket_Api>("basket-api")
    .WithReference(cache);

builder.AddNpmApp("storefront", "../Shop.Storefront")
    .WithReference(catalog)
    .WithReference(basket)
    .WithHttpEndpoint(env: "PORT")
    .WithExternalHttpEndpoints();

builder.Build().Run();
