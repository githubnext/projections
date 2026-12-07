namespace Shop.AppHost.Configuration;

/// <summary>The AppHost's settings, bound from configuration.</summary>
internal sealed class Settings
{
    public CacheSettings Cache { get; init; } = new();

    public DatabaseSettings Orders { get; init; } = new();

    public DatabaseSettings Accounts { get; init; } = new();
}
