namespace Catalogs.AppHost.Resources;

internal sealed class SeederResource(string name) : Resource(name);

internal static class Seeder
{
    private const string _name = "seeder";

    extension(IDistributedApplicationBuilder builder)
    {
        internal IResourceBuilder<SeederResource> ConfigureSeeder() =>
            builder.AddResource(new SeederResource(_name)).ExcludeFromManifest();
    }
}
