namespace Shop.AppHost.Resources;

/// <summary>The shop's services, each wired to what it depends on.</summary>
internal static class ServiceResources
{
    internal sealed record Services(IResourceBuilder<ProjectResource> Api, IResourceBuilder<ProjectResource> Identity);

    extension(IDistributedApplicationBuilder builder)
    {
        internal Services ConfigureServices(
            DatabaseContainers databases,
            IResourceBuilder<ContainerResource> cache,
            IResourceBuilder<ContainerResource> mail,
            IResourceBuilder<AzureStorageResource> storage,
            IResourceBuilder<ResourceGroup> group)
        {
            var identity = builder.AddService<Projects.Identity>("identity", databases, group)
                .WithReference(mail.SmtpEndpoint);
            var api = builder.AddService<Projects.Api>("api", databases, group)
                .WithReference(cache.GetEndpoint("tcp"))
                .WithReference(identity)
                .WaitFor(storage);
            return new Services(api, identity);
        }

        private IResourceBuilder<ProjectResource> AddService<TProject>(
            string name, DatabaseContainers databases, IResourceBuilder<ResourceGroup> group)
            where TProject : IProjectMetadata, new()
        {
            var service = builder.AddProject<TProject>(name)
                .WithParentRelationship(group);
            foreach (var database in databases.All)
            {
                service.WithReference(database).WaitFor(database);
            }

            return service;
        }

        internal void ConfigureFrontend(IResourceBuilder<ProjectResource> api)
        {
            builder
                .AddJavaScriptApp("web", "../web", "start")
                .WithExternalHttpEndpoints()
                .WithReference(api)
                .WaitFor(api);
        }
    }
}
