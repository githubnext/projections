namespace Layered.Shared;

/// <summary>Names of the backing services, as static fields rather than constants.</summary>
public static class Infrastructure
{
    private static readonly string Prefix = "layered-";

    public static readonly string Cache = Prefix + "cache";

    // Not a string: never a resource's name.
    public static readonly TimeSpan Timeout = TimeSpan.FromSeconds(30);

    // An instance field may differ per instance: not a name.
    public readonly string Instance = "instance";
}
