namespace Catalogs.AppHost.Configuration;

/// <summary>A service the AppHost runs.</summary>
internal enum Service
{
    Api,

    [Obsolete("Kept for the catalog's ordering.")]
    Identity
}
