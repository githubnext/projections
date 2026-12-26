using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// A failed build, reported as the extractor protocol's failure report (docs/contracts/extractors.md#failures-and-warnings):
/// which project failed to build, how many errors, and the first of them at its file and line relative to the project,
/// rather than the raw MSBuild line with the workspace's absolute paths. Errors a build can't resolve names for are
/// often code the repository generates before it builds, which a workspace doesn't run unless prepare steps do.
/// </summary>
internal static class BuildFailure
{
    /// <summary>
    /// Compiler errors that a name the sources use doesn't exist: C#'s missing name (<c>CS0103</c>), type or namespace
    /// (<c>CS0246</c>, <c>CS0234</c>), and Visual Basic's and F#'s. Most often the name is one the repository generates
    /// before it builds (resource classes, a type catalog), which <see cref="GeneratedHint" /> says.
    /// </summary>
    internal static readonly string[] MissingNames = ["CS0103", "CS0246", "CS0234", "BC30451", "FS0039"];

    /// <summary>What a build whose first error is a missing name (<see cref="MissingNames" />) adds to its summary.</summary>
    internal const string GeneratedHint = "a name its sources use doesn't exist, which the repository may generate before it builds (resource classes, a build script): run that generation in prepare steps in .github/projections/environment.json so a workspace has it";

    /// <summary>The endings of a project's (<c>.csproj</c>, <c>.proj</c>) or solution's file name.</summary>
    private static readonly string[] ProjectFiles = ["proj", ".sln", ".slnx", ".slnf"];

    /// <summary>What separates a project's path from the global properties it was built with in MSBuild's suffix.</summary>
    private const string BuildContext = "::";

    /// <summary>The summary of a build that failed without an error MSBuild located.</summary>
    internal const string BuildFailed = "The project's build failed: make it build with this dotnet where extraction runs";

    /// <summary>
    /// The failure of the build of <paramref name="project" /> whose <paramref name="error" /> locates no error: the
    /// requirement it says this machine doesn't meet (<see cref="Dotnet.Reported" />), else that the build failed, at the
    /// project, with what <c>dotnet</c> said, abridged.
    /// </summary>
    private static Exception Unlocated(string project, Exception error)
    {
        var abridged = DotnetOutput.Abridged(error);
        return Chains.Requirement(abridged) is not null
            ? Dotnet.Reported(abridged)
            : Extractor.Extractor.Fail(BuildFailed, new Diagnostic { Message = abridged.Message, Path = project });
    }

    /// <summary>
    /// The failure report for the failed build in <paramref name="error" />'s chain of <paramref name="project" />
    /// (relative to the project directory), when MSBuild reported an error line; otherwise, the requirement it says this
    /// machine doesn't meet, or that the build failed. What the build said goes to <paramref name="diagnostics" />, errors first.
    /// </summary>
    internal static Exception Build(Request request, string project, Exception error, TextWriter diagnostics)
    {
        ToolFailedException? failure = null;
        for (Exception? cause = error; cause is not null && failure is null; cause = cause.InnerException)
        {
            failure = cause as ToolFailedException;
        }

        if (failure is null)
        {
            return Unlocated(project, error);
        }

        var said = $"{Text.Decoded(failure.Stdout)}\n{DotnetOutput.StderrOf(failure)}";
        var errors = Errors(said);
        if (errors.Count == 0)
        {
            return Unlocated(project, error);
        }

        var first = errors[0];
        var roots = new Roots(request.Root, request.RepositoryRoot);
        // A path a compiler reported relative (`GenerateFullPaths=false`) is relative to the project that built it: the
        // one the line names, else the one requested.
        var requested = Path.Join(request.Root, project);
        var directory = Path.GetDirectoryName(first.Project ?? requested) ?? request.Root;
        var failed = first.Project is { } named ? roots.Relative(named) : project;
        var summary = $"The build of {failed} failed with {Text.Number(errors.Count)} {(errors.Count == 1 ? "error" : "errors")}";
        if (first.Code is { } code && MissingNames.Contains(code))
        {
            summary += $": {GeneratedHint}";
        }

        var located = new Diagnostic
        {
            Message = first.Message,
            Path = first.Path is { } path ? roots.Relative(Path.Combine(directory, path)) : null,
            Line = first.Path is null ? null : Position(first.Line),
            Column = first.Path is null ? null : Position(first.Column),
            Code = first.Code,
        };
        // What MSBuild said, errors first, for the log.
        DotnetHelper.Diagnose(diagnostics, DotnetOutput.Abridged(error).Message);
        return Extractor.Extractor.Fail(summary, located);
    }

    /// <summary>
    /// The distinct errors the failed <c>dotnet</c> command in <paramref name="error" />'s chain reported, in order, from
    /// all it said (<see cref="DotnetOutput.SaidInFull" />): each <c>CODE: message</c>, or its message when it has no
    /// code, without the paths MSBuild puts around it or a URL's credentials. A warning is none, even one that quotes an
    /// error.
    /// </summary>
    internal static List<string> ReportedErrors(Exception error) =>
        [.. Errors(DotnetOutput.SaidInFull(error)).Select(found => found.Code is { } code ? $"{code}: {found.Message}" : found.Message)];

    /// <summary>The distinct error lines of what a build said, parsed, in order.</summary>
    internal static List<MsbuildError> Errors(string said)
    {
        var seen = new HashSet<string>(StringComparer.Ordinal);
        return [.. Text.Lines(said)
            .Select(line => line.Trim())
            // MSBuild repeats each error in its summary.
            .Where(seen.Add)
            .Select(Parse)
            .OfType<MsbuildError>()];
    }

    /// <summary>
    /// An MSBuild error line, parsed; <see langword="null" /> for any other line, a warning that quotes an error
    /// (<c>warning : error: …</c>) included: a line is what its first marker says it is (<see cref="DotnetOutput.Kind" />).
    /// </summary>
    internal static MsbuildError? Parse(string line)
    {
        if (DotnetOutput.Kind(line) != LineKind.Error)
        {
            return null;
        }

        string? project = null;
        if (ProjectSuffix(line) is var (rest, named))
        {
            line = rest.TrimEnd();
            project = named;
        }

        if (DotnetOutput.Marker(line, "error") is not { } at)
        {
            return null;
        }

        var after = line[(at + "error".Length)..].TrimStart();
        var colon = after.IndexOf(':', StringComparison.Ordinal);
        if (colon < 0)
        {
            return null;
        }

        var code = after[..colon].Trim();
        var message = after[(colon + 1)..].Trim();
        if (message.Length == 0)
        {
            return null;
        }

        var location = line[..at].TrimEnd().TrimEnd(':').TrimEnd();
        var (path, number, column) = LocationParts(location);
        if (path is not null && ToolOrigin(path))
        {
            (path, number, column) = (null, null, null);
        }

        return new MsbuildError(path, number, column, code.Length == 0 ? null : code, DotnetOutput.WithoutCredentials(message), project);
    }

    /// <summary>
    /// The project MSBuild names at the end of a line (<c>… [/w/src/App [test]/App.csproj]</c>), and the line before it:
    /// the first <c> [</c> opening an absolute path to a project or solution file that runs to the line's closing
    /// <c>]</c> without closing a field before it (<c>] [</c> and another absolute path), so a bracketed path the message
    /// ends with (<c>[/w/lib/A.dll]</c>) stays the message's, and brackets in the project's own path
    /// (<c>[/w/App [test]/App.csproj]</c>, <c>[/w/App [/src/App.csproj]</c>, <c>[/w/Lib [test] [net8]/Lib.csproj]</c>)
    /// don't cut it short. A multi-targeted
    /// project's build context after it (<c>App.csproj::TargetFramework=net8.0</c>) isn't its path.
    /// </summary>
    private static (string Before, string Project)? ProjectSuffix(string line)
    {
        if (!line.EndsWith(']'))
        {
            return null;
        }

        var innerEnd = line.Length - 1;
        // The project's field opens at or after the last place a field closes and another absolute path opens (`] [/…`),
        // found once rather than for each place a field could open.
        var from = 0;
        for (var end = line.LastIndexOf("] [", innerEnd, StringComparison.Ordinal); end >= 0; end = end == 0 ? -1 : line.LastIndexOf("] [", end - 1, StringComparison.Ordinal))
        {
            if (end + 3 <= innerEnd && Absolute(line.AsSpan(end + 3, innerEnd - end - 3)))
            {
                from = end + 1;
                break;
            }
        }

        for (var at = line.IndexOf(" [", from, StringComparison.Ordinal); at >= 0; at = line.IndexOf(" [", at + 2, StringComparison.Ordinal))
        {
            if (at + 2 > innerEnd)
            {
                continue;
            }

            var suffix = line[(at + 2)..innerEnd];
            var context = suffix.IndexOf(BuildContext, StringComparison.Ordinal);
            var project = context < 0 ? suffix : suffix[..context];
            if (Absolute(project) && ProjectFile(project))
            {
                return (line[..at], project);
            }
        }

        return null;
    }

    /// <summary>Whether <paramref name="path" /> is absolute on any platform MSBuild runs on: <c>/…</c>, <c>\\server\…</c> or <c>C:\…</c>.</summary>
    private static bool Absolute(ReadOnlySpan<char> path) =>
        path.StartsWith('/')
        || path.StartsWith(@"\\", StringComparison.Ordinal)
        || (path.Length > 2 && char.IsAsciiLetter(path[0]) && path[1] == ':' && path[2] is '\\' or '/');

    /// <summary>
    /// Whether <paramref name="path" /> names a project (<c>.csproj</c>, <c>.vbproj</c>, <c>.fsproj</c>, <c>.proj</c>) or
    /// solution (<c>.sln</c>, <c>.slnx</c>, <c>.slnf</c>).
    /// </summary>
    private static bool ProjectFile(string path) =>
        ProjectFiles.Any(extension => path.EndsWith(extension, StringComparison.OrdinalIgnoreCase));

    /// <summary>
    /// Whether a diagnostic's origin is a tool rather than a file (<c>MSBUILD : error MSB1009</c>,
    /// <c>CSC : error CS0006</c>): it has neither a directory nor an extension.
    /// </summary>
    private static bool ToolOrigin(string location)
    {
        if (location.Contains('/', StringComparison.Ordinal) || location.Contains('\\', StringComparison.Ordinal))
        {
            return false;
        }

        // An extension follows the last dot of a name that has something before it.
        return location == ".." || location.LastIndexOf('.') <= 0;
    }

    /// <summary>
    /// A location's path and, when it says them, line and column: <c>src/App.cs(12,7)</c>, <c>src/App.cs(12,7,12,20)</c>,
    /// <c>src/App.cs(12)</c> or <c>src/App.csproj</c>.
    /// </summary>
    private static (string? Path, ulong? Line, ulong? Column) LocationParts(string location)
    {
        if (location.Length == 0)
        {
            return (null, null, null);
        }

        var open = location.EndsWith(')') ? location.LastIndexOf('(') : -1;
        if (open < 0)
        {
            return (location, null, null);
        }

        var numbers = location[(open + 1)..^1].Split(',');
        var line = Text.Unsigned(numbers[0].Trim());
        var column = numbers.Length > 1 ? Text.Unsigned(numbers[1].Trim()) : null;
        return line is null ? (location, null, null) : (location[..open], line, column);
    }

    /// <summary>A line or column the protocol can report: from 1. MSBuild's 0 (no position) is left out.</summary>
    private static long? Position(ulong? position) => position is >= 1 and <= long.MaxValue ? (long)position.Value : null;

    /// <summary>Where a failed build's paths are made relative to: the project, else the repository.</summary>
    internal sealed class Roots(string project, string? repository)
    {
        /// <summary>
        /// <paramref name="path" /> relative to the project directory, <c>/</c>-separated; one outside it, relative
        /// through the repository's root (<c>../shared/Common.cs</c>); one outside both, as it is.
        /// </summary>
        internal string Relative(string path)
        {
            var components = NativePaths.Components(path);
            var projectComponents = NativePaths.Components(project);
            if (NativePaths.Within(components, projectComponents) is { } inside)
            {
                return string.Join('/', inside);
            }

            if (repository is not null
                && NativePaths.Components(repository) is var repositoryComponents
                && NativePaths.Within(components, repositoryComponents) is { } fromRoot
                && NativePaths.Within(projectComponents, repositoryComponents) is { } projectFromRoot)
            {
                var up = string.Concat(Enumerable.Repeat("../", projectFromRoot.Count));
                return up + string.Join('/', fromRoot);
            }

            return NativePaths.Slashed(path);
        }
    }
}

/// <summary>
/// One MSBuild error line, parsed: <c>path(line,column): error CODE: message [project]</c>, each part but the message
/// optional.
/// </summary>
internal sealed record MsbuildError(string? Path, ulong? Line, ulong? Column, string? Code, string Message, string? Project);
