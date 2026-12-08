using System.Reflection;
using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;
using System.Runtime.Loader;

namespace Projections.Dotnet;

/// <summary>Where a copy of an assembly comes from.</summary>
internal enum AssemblySource
{
    /// <summary>The runtime the helper runs on (its Microsoft.NETCore.App), shared with the helper by the default load context.</summary>
    Runtime,
    /// <summary>The application's `.deps.json` and output directory: its packages and projects.</summary>
    Application,
    /// <summary>Another shared framework the application's `.runtimeconfig.json` names, such as Microsoft.AspNetCore.App.</summary>
    Framework,
}

/// <summary>A copy of an assembly that one source offers.</summary>
internal sealed record AssemblyCandidate(AssemblySource Source, string Path, Version Version)
{
    public override string ToString() => $"{Source.ToString().ToLowerInvariant()} {Version} ({Path})";
}

/// <summary>
/// The load rule "higher version wins". Of the copies of an assembly that the runtime, the application and its
/// shared frameworks offer, the one with the highest assembly version is loaded, as the .NET host chooses between an
/// application's own copy and a framework's when the application runs. An application whose packages carry a newer
/// System.Diagnostics.DiagnosticSource than the runtime's, as OpenTelemetry 1.21 does on .NET 8 to 10, thus runs with
/// its own. Equal versions keep the runtime's copy, then the application's: the helper shares the runtime's, so types
/// such as JsonElement and DiagnosticListener remain one type wherever the application allows it.
/// </summary>
internal static class HigherVersionWins
{
    public static AssemblyCandidate? Choose(IEnumerable<AssemblyCandidate> candidates) =>
        candidates.OrderBy(candidate => candidate.Source)
            .Aggregate((AssemblyCandidate?)null, (chosen, candidate) => chosen is null || candidate.Version > chosen.Version ? candidate : chosen);
}

/// <summary>
/// The examined application's assemblies, resolved as they are when the application runs: from its `.deps.json` and
/// output directory (through <see cref="AssemblyDependencyResolver"/>), the shared frameworks its `.runtimeconfig.json`
/// names, and the runtime, chosen by <see cref="HigherVersionWins"/>. An assembly whose runtime copy wins is left to
/// the default context, which the helper shares. The others load here, so an application's copy that is newer than
/// the runtime's, which the default context cannot replace, loads alongside it.
/// </summary>
internal sealed class ApplicationLoadContext : AssemblyLoadContext
{
    private readonly AssemblyDependencyResolver resolver;
    private readonly string[] frameworks;
    private readonly Dictionary<string, string> runtime;

    /// <param name="assemblyPath">The application assembly, beside its `.deps.json`.</param>
    /// <param name="frameworks">Installed directories of the application's shared frameworks other than the runtime's.</param>
    public ApplicationLoadContext(string assemblyPath, string[] frameworks) : base(Constants.ApplicationLoadContext)
    {
        resolver = new AssemblyDependencyResolver(assemblyPath);
        this.frameworks = frameworks;
        runtime = new(StringComparer.OrdinalIgnoreCase);
        var platform = AppContext.GetData(Constants.TrustedPlatformAssemblies) as string ?? "";
        foreach (var path in platform.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries))
            runtime.TryAdd(Path.GetFileNameWithoutExtension(path), path);
    }

    /// <summary>The copies of an assembly that the runtime, the application and its shared frameworks offer.</summary>
    public IEnumerable<AssemblyCandidate> Candidates(AssemblyName name)
    {
        if (name.Name is null) yield break;
        // Satellite assemblies come only from the application, which has them by culture.
        var neutral = string.IsNullOrEmpty(name.CultureName);
        if (neutral && runtime.TryGetValue(name.Name, out var platform)) yield return Candidate(AssemblySource.Runtime, platform);
        if (resolver.ResolveAssemblyToPath(name) is { } local) yield return Candidate(AssemblySource.Application, local);
        if (!neutral) yield break;
        var framework = frameworks.Select(directory => Path.Combine(directory, name.Name + ".dll")).FirstOrDefault(File.Exists);
        if (framework is not null) yield return Candidate(AssemblySource.Framework, framework);
    }

    protected override Assembly? Load(AssemblyName name)
    {
        var chosen = HigherVersionWins.Choose(Candidates(name));
        if (chosen is null || chosen.Source == AssemblySource.Runtime) return null;
        return LoadFromAssemblyPath(chosen.Path);
    }

    protected override IntPtr LoadUnmanagedDll(string name) =>
        resolver.ResolveUnmanagedDllToPath(name) is { } path ? LoadUnmanagedDllFromPath(path) : IntPtr.Zero;

    private static AssemblyCandidate Candidate(AssemblySource source, string path)
    {
        // Read from metadata: AssemblyName.GetAssemblyName loads by name itself, which would come back here.
        using var reader = new PEReader(File.OpenRead(path));
        return new(source, path, reader.GetMetadataReader().GetAssemblyDefinition().Version);
    }
}
