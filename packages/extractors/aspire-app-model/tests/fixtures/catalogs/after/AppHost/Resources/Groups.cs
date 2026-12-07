namespace Catalogs.AppHost.Resources;

internal sealed class GroupResource(string name) : Resource(name);

internal static class Groups
{
    extension(IDistributedApplicationBuilder builder)
    {
        internal IResourceBuilder<GroupResource> AddGroup(string name) =>
            builder.AddResource(new GroupResource(name)).ExcludeFromManifest();
    }
}
