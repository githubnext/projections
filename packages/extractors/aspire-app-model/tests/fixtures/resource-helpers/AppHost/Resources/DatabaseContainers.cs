namespace Shop.AppHost.Resources;

/// <summary>The databases the AppHost runs in containers; a member is null when its engine is off.</summary>
internal sealed record DatabaseContainers
{
    internal IResourceBuilder<PostgresDatabaseResource>? Orders { get; init; }

    internal IResourceBuilder<PostgresDatabaseResource>? Accounts { get; init; }

    internal IEnumerable<IResourceBuilder<IResourceWithConnectionString>> All =>
        new IResourceBuilder<IResourceWithConnectionString>?[] { Orders, Accounts }
            .OfType<IResourceBuilder<IResourceWithConnectionString>>();
}
