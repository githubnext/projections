namespace Shop.AppHost.Resources;

/// <summary>The cache container, persisted on a named volume.</summary>
internal static class CacheResource
{
    private const string _endpointName = "tcp";

    private const int _containerPort = 6379;

    extension(IDistributedApplicationBuilder builder)
    {
        internal IResourceBuilder<ContainerResource> ConfigureCache()
        {
            var (image, tag) = builder.Settings.Cache.GetImageParts();

            return builder
                .AddContainer("cache", image, tag)
                .WithLifetime(ContainerLifetime.Persistent)
                .WithEndpoint(port: builder.Settings.Cache.Port, name: _endpointName, targetPort: _containerPort)
                .WithVolume("cache-data", "/data");
        }
    }
}
