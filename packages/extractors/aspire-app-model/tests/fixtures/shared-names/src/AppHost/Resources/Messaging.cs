using Shop.Shared;

namespace Shop.AppHost.Resources;

public static class MessagingResources
{
    extension(IDistributedApplicationBuilder builder)
    {
        public IResourceBuilder<RabbitMQServerResource> AddMessaging()
            => builder.AddRabbitMQ(Services.Messaging).WithManagementPlugin();

        public IDistributedApplicationBuilder ConfigureWorkers(
            IResourceBuilder<ProjectResource> api,
            IResourceBuilder<RabbitMQServerResource> bus)
        {
            builder.AddContainer("billing-worker", "shop/billing")
                .WithReference(bus)
                .WithReference(api)
                .WaitFor(bus);
            return builder;
        }
    }
}
