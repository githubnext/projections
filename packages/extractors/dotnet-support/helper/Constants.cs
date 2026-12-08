namespace Projections.Dotnet;

/// <summary>Names the helper shares with the .NET runtime, the examined application and the extractor that runs it.</summary>
internal static class Constants
{
    /// <summary>The name of the <see cref="ApplicationLoadContext"/>, as diagnostics show it.</summary>
    public const string ApplicationLoadContext = "Projections application";

    /// <summary>The runtime's own shared framework: the helper's, supplied through the default load context.</summary>
    public const string RuntimeFramework = "Microsoft.NETCore.App";

    /// <summary>The runtime property listing the assemblies of the default load context (its trusted platform assemblies).</summary>
    public const string TrustedPlatformAssemblies = "TRUSTED_PLATFORM_ASSEMBLIES";

    /// <summary>The runtime property naming the `.deps.json` files of the process's dependency context.</summary>
    public const string DependencyContextFiles = "APP_CONTEXT_DEPS_FILES";

    public const string DiagnosticSourceAssembly = "System.Diagnostics.DiagnosticSource";
    public const string DiagnosticListenerType = "System.Diagnostics.DiagnosticListener";

    /// <summary>The diagnostic listener whose HostBuilding and HostBuilt events stop a minimal host.</summary>
    public const string HostingListener = "Microsoft.Extensions.Hosting";

    public const string JsonElementType = "System.Text.Json.JsonElement";
    public const string JsonDocumentType = "System.Text.Json.JsonDocument";
    public const string JsonDocumentOptionsType = "System.Text.Json.JsonDocumentOptions";

    /// <summary>
    /// The stderr line that precedes the helper's failure summary. The extractor (`FAILURE_MARKER` in
    /// `src/output.rs`) shows the summary first, however much the application wrote before it.
    /// </summary>
    public const string FailureMarker = "Projections.Dotnet failure:";

    /// <summary>The most exceptions of a failure's chain the summary names.</summary>
    public const int FailureCauses = 8;
}
