namespace Shop.AppHost.Resources;

/// <summary>A Postgres server and its databases, each optional.</summary>
internal static class DatabaseResources
{
    private const string _serverName = "postgres";

    extension(IDistributedApplicationBuilder builder)
    {
        internal DatabaseContainers ConfigureDatabases(IResourceBuilder<ResourceGroup> group)
        {
            var settings = builder.Settings;
            var server = builder.AddServer(group);
            return new DatabaseContainers
            {
                Orders = settings.Orders.Enabled ? server.AddDatabase("ordersdb") : null,
                Accounts = settings.Accounts.Enabled ? server.AddDatabase("accountsdb", "accounts") : null
            };
        }

        private IResourceBuilder<PostgresServerResource> AddServer(IResourceBuilder<ResourceGroup> group)
        {
            var password = builder.AddParameter("postgres-password", secret: true);
            return builder
                .AddPostgres(_serverName, password: password)
                .WithParentRelationship(group)
                .WithContainerSettings()
                .WithDataVolume();
        }
    }

    extension<TContainer>(IResourceBuilder<TContainer> container) where TContainer : ContainerResource
    {
        private IResourceBuilder<TContainer> WithContainerSettings()
        {
            container.WithLifetime(ContainerLifetime.Persistent);
            return container;
        }
    }
}
