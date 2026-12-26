using System.Text;
using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// The repository's own <c>dotnet</c>, and the environment .NET extraction runs it with: <see cref="Executable" /> and
/// <see cref="Environment" />.
/// </summary>
internal sealed class Dotnet
{
    /// <summary>
    /// The SDK's first-run steps that would change the user's machine, turned off for every <c>dotnet</c> an extraction
    /// runs. The SDK keeps its first-run sentinels in the CLI home, and each extraction has a private one, so without
    /// these every extraction would run them again.
    /// </summary>
    internal static readonly (string Name, string Value)[] FirstRun =
    [
        // Adds the CLI home's `.dotnet/tools` to the persistent user PATH (on Windows, HKCU\Environment): one more
        // entry, to a deleted directory, per extraction.
        ("DOTNET_ADD_GLOBAL_TOOLS_TO_PATH", "false"),
        // Creates the ASP.NET Core HTTPS development certificate in the user's certificate store when it has none.
        ("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false"),
        // Checks, and repairs from the network, the workloads of earlier SDK feature bands, outside CI.
        ("DOTNET_SKIP_WORKLOAD_INTEGRITY_CHECK", "true"),
    ];

    /// <summary>The commands whose failure says first which errors it had, however many warnings followed them.</summary>
    private static readonly string[] Builds = ["build", "restore", "publish", "msbuild"];

    /// <summary>The variables the definition grants (<c>execution.environment</c>) that this process received.</summary>
    private readonly IReadOnlyDictionary<string, string> granted;

    /// <summary>Where what each successful run wrote to stderr goes.</summary>
    private readonly TextWriter diagnostics;

    private Dotnet(string executable, Dictionary<string, string> environment, IReadOnlyDictionary<string, string> granted, TextWriter diagnostics)
    {
        Executable = executable;
        Environment = environment;
        this.granted = granted;
        this.diagnostics = diagnostics;
    }

    /// <summary>The <c>dotnet</c> to run (<see cref="ExecutableOf" />).</summary>
    internal string Executable { get; }

    /// <summary>The variables every run sets over the base environment and the definition's grants.</summary>
    internal Dictionary<string, string> Environment { get; }

    /// <summary>
    /// <c>inputs.dotnet</c> (default <c>dotnet</c> on <c>PATH</c>); a relative path with a separator is the revision's
    /// own file.
    /// </summary>
    internal static string ExecutableOf(Request request)
    {
        try
        {
            var configured = DotnetValues.Input(request, "dotnet", "dotnet");
            return configured.AsSpan().IndexOfAny('/', '\\') >= 0 && !Path.IsPathFullyQualified(configured)
                ? RepositoryPaths.Resolve(request.Root, configured)
                : configured;
        }
        catch (ExtractorFailedException error)
        {
            throw Extractor.Extractor.Fail(DotnetInput, error.First?.Message ?? error.Message);
        }
        catch (IOException error)
        {
            throw Extractor.Extractor.Fail(DotnetInput, error.Message);
        }
    }

    /// <summary>The summary of an <c>inputs.dotnet</c> that isn't a <c>dotnet</c> to run.</summary>
    internal const string DotnetInput = "inputs.dotnet isn't a dotnet to run: set it to its executable, or leave it out to use dotnet on PATH";

    /// <summary>The summary of a <c>dotnet</c> that can't be run.</summary>
    internal const string DotnetMissing = "The repository's .NET SDK (8.0 or newer) can't be run: install it where extraction runs, or set inputs.dotnet to its executable";

    /// <summary>The summary of a <c>dotnet</c> without the SDK the repository selects.</summary>
    internal const string SdkMissing = "The .NET SDK the repository selects isn't installed: install it where extraction runs, or set inputs.dotnet to a dotnet that has it";

    /// <summary>
    /// <paramref name="error" />, reported as the requirement of .NET extraction's it says this machine doesn't meet
    /// (<see cref="Chains.Requirement" />), when it says one: the requirement's summary, with the error's message as its
    /// first error's.
    /// </summary>
    internal static Exception Reported(Exception error) =>
        Chains.Requirement(error) is { } summary ? Extractor.Extractor.Fail(summary, error.Message) : error;

    /// <summary>
    /// The configured <c>dotnet</c> with a private CLI home under <paramref name="scratch" /> (unless the definition
    /// grants <c>DOTNET_CLI_HOME</c>), no telemetry, logo, node reuse or first-run changes to the machine
    /// (<see cref="FirstRun" />) and the <c>DOTNET_ROOT</c> of an absolute executable; <see cref="UsePackages" /> gives
    /// restores NuGet's scratch folder. What a successful run writes to stderr goes to <paramref name="diagnostics" />.
    /// </summary>
    internal static Dotnet Create(Request request, string scratch, TextWriter diagnostics)
    {
        var executable = ExecutableOf(request);
        var environment = new Dictionary<string, string>(StringComparer.Ordinal)
        {
            ["DOTNET_CLI_TELEMETRY_OPTOUT"] = "1",
            ["DOTNET_NOLOGO"] = "1",
            ["MSBUILDDISABLENODEREUSE"] = "1",
            ["DOTNET_CLI_HOME"] = Path.Join(scratch, "home"),
        };
        var forwarded = request.ToolEnvironment(["SystemRoot", "DOTNET_ROOT"]);
        foreach (var name in new[] { "SystemRoot", "DOTNET_ROOT" })
        {
            if (forwarded.TryGetValue(name, out var value))
            {
                environment[name] = value;
            }
        }

        var names = request.Definition["execution"] is JsonObject execution && execution.TryGetPropertyValue("environment", out var listed)
            ? DotnetValues.Strings(listed, "execution.environment")
            : [];
        var granted = request.ToolEnvironment(names);
        foreach (var (name, value) in FirstRun)
        {
            // And every spelling of it the definition grants: Windows' environment ignores case, so a granted
            // `dotnet_add_global_tools_to_path` would otherwise reach dotnet in its place.
            environment[name] = value;
            foreach (var spelling in granted.Keys.Where(key => Ascii.EqualsIgnoreCase(key, name)))
            {
                environment[spelling] = value;
            }
        }

        if (granted.TryGetValue("DOTNET_CLI_HOME", out var home))
        {
            environment["DOTNET_CLI_HOME"] = home;
        }

        if (Path.IsPathFullyQualified(executable))
        {
            environment["DOTNET_ROOT"] = Path.GetDirectoryName(executable)!;
        }

        return new Dotnet(executable, environment, granted, diagnostics);
    }

    /// <summary>
    /// Restores of the project in <paramref name="directory" /> use the granted <c>NUGET_PACKAGES</c>, else the folder
    /// <see cref="Packages" /> chooses (or the repository's configuration does), with an HTTP cache of its own
    /// (<see cref="HttpCache" />), and share NuGet's locks for both with every other extraction using that folder
    /// (<see cref="Scratch" />).
    /// </summary>
    internal void UsePackages(Request request, string directory, string scratch)
    {
        // Each project chooses its own folders: an earlier project's NUGET_PACKAGES would hide this one's nuget.config
        // from the probe, and its scratch folder would lock another folder. A granted variable is the definition's,
        // never in this environment.
        foreach (var derived in new[] { "NUGET_PACKAGES", "NUGET_SCRATCH", "NUGET_HTTP_CACHE_PATH" })
        {
            Environment.Remove(derived);
        }

        var (packages, set) = granted.TryGetValue("NUGET_PACKAGES", out var named) && named.Length > 0
            ? (named, true)
            : Packages(request, directory, scratch);

        // A folder this extraction can't write, such as one in a read-only cache prepared beforehand, can't hold the lock
        // files NuGet writes even to read it, or an HTTP cache: NuGet keeps its own default for it then. In a packages
        // folder that doesn't exist yet NuGet makes them. Only a folder extraction chooses, not one the definition grants,
        // is tried.
        var isPrivate = NativePaths.StartsWith(packages, scratch);
        var exists = Directory.Exists(packages);
        bool Usable(string folder) => isPrivate || !exists || CanWrite(folder);
        var (locks, httpCache) = (Path.Join(packages, Scratch), Path.Join(packages, HttpCache));

        // NuGet's locks for a packages folder are in the scratch folder inside it, whoever restores into it, the Rust
        // extractors too. A private folder has nothing to share; a granted NUGET_SCRATCH applies as it is.
        var sharedLocks = Granted(request, "NUGET_SCRATCH") || isPrivate || Usable(locks);
        if (!Granted(request, "NUGET_SCRATCH") && !isPrivate && sharedLocks)
        {
            Environment["NUGET_SCRATCH"] = locks;
        }

        // NuGet's HTTP cache, which those locks cover too, goes with the packages folder: by default it is the user's own
        // on Windows, which extractions restoring into other folders, under other locks, would share. Without shared locks
        // it stays NuGet's own, since restores sharing it then would write it under locks of their own.
        if (!Granted(request, "NUGET_HTTP_CACHE_PATH") && sharedLocks && Usable(httpCache))
        {
            Environment["NUGET_HTTP_CACHE_PATH"] = httpCache;
        }

        if (set)
        {
            Environment["NUGET_PACKAGES"] = packages;
        }
    }

    /// <summary>
    /// Runs <c>dotnet</c> with <paramref name="arguments" /> in <paramref name="directory" /> (it requires trust),
    /// reporting a missing <c>dotnet</c> or SDK as the requirement it is, a failed build or restore by its errors
    /// first, and no failed command with the credentials of a URL it wrote.
    /// </summary>
    internal string Run(Request request, string directory, IReadOnlyList<string> arguments, ReadOnlyMemory<byte>? stdin)
    {
        // A failed build or restore says first which errors it had, however many warnings followed them.
        var builds = arguments.Count > 0 && Builds.Contains(arguments[0]);
        try
        {
            return RunUnabridged(request, directory, arguments, stdin);
        }
        catch (Exception error) when (builds)
        {
            throw DotnetOutput.Abridged(error);
        }
        catch (Exception error)
        {
            throw DotnetOutput.Redacted(error);
        }
    }

    /// <summary>
    /// <see cref="Run" /> keeping all a failed command said (<see cref="DotnetOutput.SaidInFull" />), for a caller that
    /// tells why it failed before <see cref="DotnetOutput.Abridged" /> reports it.
    /// </summary>
    internal string RunUnabridged(Request request, string directory, IReadOnlyList<string> arguments, ReadOnlyMemory<byte>? stdin)
    {
        var command = new ToolCommand(Executable, arguments)
        {
            WorkingDirectory = directory,
            StdinBytes = stdin,
            Environment = new Dictionary<string, string>(Environment, StringComparer.Ordinal),
        };
        ToolOutput output;
        try
        {
            output = request.Run(command);
        }
        catch (ToolException error)
        {
            throw SdkNotFound(Unavailable(error, Executable));
        }

        // What it wrote to stderr (a build's warnings, the helper's notes on what it left out) is kept for the log.
        DotnetHelper.Diagnose(diagnostics, output.Stderr);
        return output.Stdout;
    }

    /// <summary>
    /// Leads a failure of <c>dotnet</c> to find the SDK the repository selects (its <c>global.json</c>) with that, rather
    /// than leaving it among the advice and links dotnet writes, whose order differs between commands and versions.
    /// </summary>
    internal static Exception SdkNotFound(Exception error)
    {
        var said = error.Message;
        if (!said.Contains("A compatible .NET SDK was not found", StringComparison.Ordinal))
        {
            return error;
        }

        const string prefix = "Requested SDK version:";
        var requested = Text.Lines(said)
            .Select(line => line.Trim())
            .FirstOrDefault(line => line.StartsWith(prefix, StringComparison.Ordinal))?[prefix.Length..]
            .Trim();
        return new ContextException(
            requested is { Length: > 0 } version
                ? $"A compatible .NET SDK was not found: the repository's global.json requests SDK {version}. Install it where extraction runs (for example with actions/setup-dotnet and global-json-file), or set inputs.dotnet to a dotnet that has it"
                : "A compatible .NET SDK was not found. Install the repository's .NET SDK where extraction runs (for example with actions/setup-dotnet), or set inputs.dotnet to a dotnet that has it",
            error)
        {
            Summary = SdkMissing,
        };
    }

    /// <summary>Replaces a failure to start <c>dotnet</c> with the explicit runtime requirement.</summary>
    internal static Exception Unavailable(Exception error, string executable) =>
        Chains.Holds<ToolNotStartedException>(error)
            ? new ContextException(
                $".NET extraction requires the repository's .NET SDK (8.0 or newer); `{executable}` could not be run. Install it in CI (for example with actions/setup-dotnet) or set inputs.dotnet to its executable",
                error)
            {
                Summary = DotnetMissing,
            }
            : error;

    /// <summary>
    /// The NuGet global packages folder for application restores, and whether to set it (<c>NUGET_PACKAGES</c>) rather
    /// than leave it to NuGet. The repository's own NuGet configuration wins: when a <c>nuget.config</c> above the
    /// project sets <c>globalPackagesFolder</c>, it is that folder, unset, so NuGet uses it. Otherwise restores reuse the user's
    /// folder, as the user's own builds do: <c>NUGET_PACKAGES</c>, else <c>.nuget/packages</c> under the NuGet home
    /// (<c>DOTNET_CLI_HOME</c>, else <c>HOME</c>/<c>USERPROFILE</c>). A project's <c>RestorePackagesPath</c> still
    /// overrides any of these. Without any home, restores use a private folder.
    /// </summary>
    private (string Folder, bool Set) Packages(Request request, string directory, string scratch)
    {
        // NuGet itself lets NUGET_PACKAGES override configuration.
        if (request.ToolEnvironment(["NUGET_PACKAGES"]).TryGetValue("NUGET_PACKAGES", out var packages) && packages.Length > 0)
        {
            return (packages, true);
        }

        if (RepositoryPackages(request, directory) is { } configured)
        {
            return (configured, false);
        }

        return (NugetHome(request) is { } home ? Path.Join(home, "packages") : Path.Join(scratch, "packages"), true);
    }

    /// <summary>
    /// The user's NuGet home (<c>.nuget</c> under <c>DOTNET_CLI_HOME</c>, else <c>HOME</c> or <c>USERPROFILE</c>), when
    /// the definition grants one.
    /// </summary>
    private static string? NugetHome(Request request)
    {
        var user = request.ToolEnvironment(["DOTNET_CLI_HOME", "HOME", "USERPROFILE"]);
        string? Set(string name) => user.TryGetValue(name, out var value) && value.Length > 0 ? value : null;
        var home = Set("DOTNET_CLI_HOME") ?? (OperatingSystem.IsWindows() ? Set("USERPROFILE") : Set("HOME"));
        return home is null ? null : Path.Join(home, ".nuget");
    }

    /// <summary>
    /// NuGet's scratch folder (<c>NUGET_SCRATCH</c>) for restores into a packages folder, inside it, unless the definition
    /// grants one. NuGet keeps its cross-process locks there (<c>lock/</c>), and they are what make concurrent restores
    /// sharing one packages folder take turns extracting a package. Its default is under the temporary directory (or, on
    /// Linux, the NuGet home under <c>DOTNET_CLI_HOME</c>), both private to each extraction, so parallel extractions (a
    /// sweep's) would never see each other's locks and would delete each other's half-extracted packages. Keyed by the
    /// folder alone, every extraction using it, with a home or without, here or in the Rust extractors, takes the same
    /// locks. No package ID can name it.
    /// </summary>
    internal const string Scratch = ".projections-scratch";

    /// <summary>
    /// NuGet's HTTP cache (<c>NUGET_HTTP_CACHE_PATH</c>) for restores into a packages folder, inside it, unless the
    /// definition grants one: the lock folder (<see cref="Scratch" />) is the packages folder's, so the HTTP cache its
    /// locks cover is too. No package ID can name it.
    /// </summary>
    internal const string HttpCache = ".projections-http-cache";

    /// <summary>
    /// Whether this extraction can write in the directory <paramref name="path" />, making it if it must: a file it makes
    /// there, removed when closed, says so, since a directory an earlier extraction made can be on what is now a
    /// read-only mount.
    /// </summary>
    private static bool CanWrite(string path)
    {
        try
        {
            Directory.CreateDirectory(path);
            using var probe = new FileStream(
                Path.Join(path, $".projections-write-probe-{Guid.NewGuid():N}"),
                FileMode.CreateNew,
                FileAccess.Write,
                FileShare.None,
                1,
                FileOptions.DeleteOnClose);
            return true;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    /// <summary>Whether the definition grants the variable <paramref name="name" />, which then applies as it is.</summary>
    private static bool Granted(Request request, string name) =>
        request.ToolEnvironment([name]).TryGetValue(name, out var value) && value.Length > 0;

    /// <summary>
    /// The global packages folder <c>dotnet nuget locals global-packages --list</c> reports in <paramref name="output" />,
    /// as it reports it: a root such as <c>/</c> or <c>D:\</c> keeps its separator, so the folders inside it stay inside it.
    /// </summary>
    internal static string? ReportedFolder(string output)
    {
        const string prefix = "global-packages:";
        return Text.Lines(output)
            .Select(line => line.Trim())
            .FirstOrDefault(line => line.StartsWith(prefix, StringComparison.Ordinal))?[prefix.Length..]
            .Trim();
    }

    /// <summary>
    /// Asks NuGet, from the project directory and without user-level configuration, which <c>globalPackagesFolder</c> the
    /// repository's configuration sets, if any; NuGet applies its own rules for <c>nuget.config</c> discovery,
    /// <c>&lt;clear /&gt;</c> and relative paths.
    /// </summary>
    private string? RepositoryPackages(Request request, string directory)
    {
        var output = Run(request, directory, ["nuget", "locals", "global-packages", "--list"], null);

        var folder = ReportedFolder(output)
            ?? throw new InvalidOperationException("`dotnet nuget locals global-packages --list` did not report a folder");
        if (!Environment.TryGetValue("DOTNET_CLI_HOME", out var home))
        {
            throw new InvalidOperationException("DOTNET_CLI_HOME is always set for .NET extraction");
        }

        return NativePaths.Same(folder, Path.Join(home, ".nuget", "packages")) ? null : folder;
    }
}
