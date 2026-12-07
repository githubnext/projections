using Catalogs.AppHost.Configuration;

namespace Catalogs.AppHost.Resources;

internal static class Services
{
    extension(IDistributedApplicationBuilder builder)
    {
        internal IReadOnlyDictionary<Service, IResourceBuilder<ProjectResource>> ConfigureServices(
            IResourceBuilder<PostgresDatabaseResource> vault,
            IResourceBuilder<ContainerResource> mail,
            IResourceBuilder<GroupResource> group)
        {
            var services = Enum.GetValues<Service>().ToDictionary(service => service, service => service switch
            {
                Service.Api => builder.AddService<Projects.Api>(service, vault, mail),
                Service.Identity => builder.AddService<Projects.Identity>(service, vault, mail)
            });
            foreach (var service in services.Values)
            {
                service.WithParentRelationship(group);
            }

            return services;
        }

        private IResourceBuilder<ProjectResource> AddService<TProject>(
            Service service,
            IResourceBuilder<PostgresDatabaseResource> vault,
            IResourceBuilder<ContainerResource> mail)
            where TProject : IProjectMetadata, new()
        {
            return builder.AddProject<TProject>(service.Name)
                .WithReference(vault)
                .WaitFor(vault)
                .WithReference(mail);
        }
    }
}
