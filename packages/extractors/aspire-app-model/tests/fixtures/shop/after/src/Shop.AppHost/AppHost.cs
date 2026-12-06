var builder = DistributedApplication.CreateBuilder(args);

var postgresPassword = builder.AddParameter("postgres-password", secret: true);
var postgres = builder.AddPostgres("postgres", password: postgresPassword)
    .WithDataVolume()
    .WithLifetime(ContainerLifetime.Persistent);
var catalogDb = postgres.AddDatabase("catalogdb");
var orderingDb = postgres.AddDatabase("orderingdb");

var cache = builder.AddRedis("cache")
    .WithRedisInsight();

var messaging = builder.AddMessaging("messaging");

// Migrations run to completion before the catalog starts.
var migrations = builder.AddContainer("catalog-migrations", "shop/catalog-migrations", "1.4")
    .WithReference(catalogDb)
    .WaitFor(catalogDb);

var catalog = builder.AddProject<Projects.Shop_Catalog_Api>("catalog-api")
    .WithReference(catalogDb)
    .WaitForCompletion(migrations)
    .WithReference(cache)
    .WithReplicas(2);

var basket = builder.AddProject<Projects.Shop_Basket_Api>("basket-api")
    .WithReference(cache)
    .WaitFor(cache);

var ordering = builder.AddProject<Projects.Shop_Ordering_Api>("ordering-api")
    .WithDatabase(orderingDb)
    .WithMessaging(messaging);

builder.AddProject<Projects.Shop_Ordering_Worker>("ordering-worker")
    .WithMessaging(messaging);

builder.AddNpmApp("storefront", "../Shop.Storefront")
    .WithReference(catalog)
    .WithReference(basket)
    .WithReference(ordering)
    .WithHttpEndpoint(env: "PORT")
    .WithExternalHttpEndpoints();

if (builder.ExecutionContext.IsPublishMode)
{
    builder.AddAzureContainerAppEnvironment("aca");
}

builder.Build().Run();

static class AppModelExtensions
{
    public static IResourceBuilder<RabbitMQServerResource> AddMessaging(this IDistributedApplicationBuilder builder, string name)
        => builder.AddRabbitMQ(name).WithManagementPlugin();

    public static IResourceBuilder<T> WithDatabase<T>(this IResourceBuilder<T> resource, IResourceBuilder<PostgresDatabaseResource> database)
        where T : IResourceWithEnvironment, IResourceWithWaitSupport
        => resource.WithReference(database).WaitFor(database);

    public static IResourceBuilder<T> WithMessaging<T>(this IResourceBuilder<T> resource, IResourceBuilder<RabbitMQServerResource> messaging)
        where T : IResourceWithEnvironment, IResourceWithWaitSupport
    {
        resource.WithReference(messaging);
        return resource.WaitFor(messaging);
    }
}
