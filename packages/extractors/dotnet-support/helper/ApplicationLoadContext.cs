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
/// The load rule "a runtime winner is shared unless it depends on an override". An assembly whose runtime copy wins
/// (<see cref="HigherVersionWins"/>) is shared with the helper through the default load context, so types such as
/// JsonElement remain one type, unless it references, directly or through other runtime assemblies, an assembly
/// whose application or framework copy wins. An assembly binds its references in the context that loads it: in the
/// default context, the runtime's System.Net.Http.Json would bind the runtime's System.Text.Json even where the
/// application carries System.Text.Json 11, so a method taking JsonSerializerOptions would not accept the
/// application's. Such an assembly loads from the runtime's copy into the application's context instead, where its
/// references resolve as the application's do.
/// </summary>
internal static class SharedUnlessOverridden
{
    /// <param name="name">The assembly whose runtime copy won.</param>
    /// <param name="winner">Which source's copy of an assembly wins, or null when none offers it.</param>
    /// <param name="references">The names of the assemblies a runtime assembly references.</param>
    public static bool Shared(string name, Func<string, AssemblySource?> winner, Func<string, IEnumerable<string>> references)
    {
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { name };
        var pending = new Stack<string>([name]);
        while (pending.TryPop(out var current))
        {
            foreach (var reference in references(current).Where(seen.Add))
            {
                var source = winner(reference);
                if (source is null) continue;
                if (source != AssemblySource.Runtime) return false;
                pending.Push(reference);
            }
        }
        return true;
    }
}

/// <summary>
/// The examined application's assemblies, resolved as they are when the application runs: from its `.deps.json` and
/// output directory (through <see cref="AssemblyDependencyResolver"/>), the shared frameworks its `.runtimeconfig.json`
/// names, and the runtime, chosen by <see cref="HigherVersionWins"/>. An assembly whose runtime copy wins is left to
/// the default context, which the helper shares, unless it depends on one the application overrides
/// (<see cref="SharedUnlessOverridden"/>). The others load here, so an application's copy that is newer than the
/// runtime's, which the default context cannot replace, loads alongside it, and so do the runtime assemblies that
/// bind to it. What the default context cannot find and only the application offers comes from here as well
/// (<see cref="ProvideToDefault"/>).
/// </summary>
internal sealed class ApplicationLoadContext : AssemblyLoadContext
{
    private readonly AssemblyDependencyResolver resolver;
    private readonly string[] frameworks;
    private readonly Dictionary<string, string> runtime;
    /// <summary>The winning copy of each culture-neutral assembly asked about, by name; guarded by <see cref="sharing"/>.</summary>
    private readonly Dictionary<string, AssemblyCandidate?> winners = new(StringComparer.OrdinalIgnoreCase);
    /// <summary>Whether each runtime winner is shared with the helper, by name: Load runs on any thread that loads.</summary>
    private readonly Dictionary<string, bool> sharing = new(StringComparer.OrdinalIgnoreCase);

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

    /// <summary>
    /// The load rule "an assembly only the application provides loads from the application", for the default context
    /// as well as this one. The default context, which the helper shares with the runtime winners, binds only the
    /// runtime's assemblies. An assembly the runtime lacks that the default context is asked for, which only the
    /// application carries, comes from this context (<see cref="HigherVersionWins"/>), so both share one copy. An
    /// assembly the runtime offers stays the default context's to bind. The helper's own types reference only the
    /// runtime (its Roslyn code is <see cref="Constants.PublicApiAssembly"/>, which dotnet-di and efcore-schema never
    /// load), so an application's startup that reads the types of every loaded assembly can read them too.
    /// </summary>
    /// <remarks>Handles <see cref="AssemblyLoadContext.Resolving"/> of <see cref="AssemblyLoadContext.Default"/>.</remarks>
    public Assembly? ProvideToDefault(AssemblyLoadContext context, AssemblyName name)
    {
        var chosen = HigherVersionWins.Choose(Candidates(name));
        if (chosen is null || chosen.Source == AssemblySource.Runtime) return null;
        return LoadFromAssemblyName(name);
    }

    protected override Assembly? Load(AssemblyName name)
    {
        var chosen = HigherVersionWins.Choose(Candidates(name));
        if (chosen is null) return null;
        if (chosen.Source == AssemblySource.Runtime && Shared(chosen)) return null;
        return LoadFromAssemblyPath(chosen.Path);
    }

    /// <summary>Whether a runtime winner is left to the default context (<see cref="SharedUnlessOverridden"/>).</summary>
    private bool Shared(AssemblyCandidate chosen)
    {
        var name = Path.GetFileNameWithoutExtension(chosen.Path);
        lock (sharing)
        {
            if (!sharing.TryGetValue(name, out var shared))
                sharing[name] = shared = SharedUnlessOverridden.Shared(name, Winner, References);
            return shared;
        }
    }

    private AssemblySource? Winner(string name)
    {
        if (!winners.TryGetValue(name, out var chosen))
            winners[name] = chosen = HigherVersionWins.Choose(Candidates(new AssemblyName(name)));
        return chosen?.Source;
    }

    /// <summary>The assemblies a runtime assembly references, read from its metadata.</summary>
    private IEnumerable<string> References(string name)
    {
        if (!runtime.TryGetValue(name, out var path)) return [];
        using var reader = new PEReader(File.OpenRead(path));
        var metadata = reader.GetMetadataReader();
        return metadata.AssemblyReferences.Select(reference => metadata.GetString(metadata.GetAssemblyReference(reference).Name)).ToArray();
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
