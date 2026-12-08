using System.Reflection;

namespace Projections.Dotnet;

/// <summary>
/// What the helper reports when it fails: each exception of the failure's chain by its type and message and, for an
/// assembly that could not be loaded, the assembly and version requested and the copies the application's load
/// context was offered. The helper writes it last, after the stack trace, and the extractor shows it first.
/// </summary>
internal static class Failure
{
    public static string Describe(Exception error)
    {
        var lines = new List<string>();
        var requested = new HashSet<string>(StringComparer.Ordinal);
        foreach (var (exception, index) in Chain(error).Take(Constants.FailureCauses).Select((exception, index) => (exception, index)))
        {
            var prefix = index == 0 ? "" : "Caused by ";
            lines.Add($"{prefix}{exception.GetType().FullName}: {Block(exception.Message)}");
            if (FileOf(exception) is { } file && requested.Add(file)) lines.AddRange(Requested(file));
        }
        return Bounded(string.Join('\n', lines));
    }

    /// <summary>The summary's first <see cref="Constants.FailureSummaryLength"/> characters, so it fits the stderr the extractor keeps.</summary>
    private static string Bounded(string summary)
    {
        if (summary.Length <= Constants.FailureSummaryLength) return summary;
        var end = Constants.FailureSummaryLength;
        if (char.IsHighSurrogate(summary[end - 1])) end--;
        return summary[..end] + "…";
    }

    /// <summary>Text without blank lines, which end the summary.</summary>
    private static string Block(string text) =>
        string.Join('\n', text.Split('\n').Select(line => line.TrimEnd()).Where(line => line.Length > 0));

    /// <summary>The exception and those it wraps, depth first.</summary>
    private static IEnumerable<Exception> Chain(Exception error)
    {
        yield return error;
        IEnumerable<Exception?> inner = error switch
        {
            AggregateException aggregate => aggregate.InnerExceptions,
            ReflectionTypeLoadException types => types.LoaderExceptions,
            _ => [error.InnerException],
        };
        foreach (var exception in inner.OfType<Exception>())
            foreach (var nested in Chain(exception)) yield return nested;
    }

    private static string? FileOf(Exception exception) => exception switch
    {
        FileLoadException load => load.FileName,
        FileNotFoundException missing => missing.FileName,
        BadImageFormatException image => image.FileName,
        _ => null,
    };

    /// <summary>The assembly a load failure requested and what each source offers of it; or else the file.</summary>
    private static IEnumerable<string> Requested(string file)
    {
        if (Path.IsPathRooted(file) || AssemblyNamed(file) is not { Version: not null } name)
        {
            yield return $"File: {file}";
            yield break;
        }
        yield return $"Requested assembly: {name.FullName}";
        var candidates = Offered(name);
        if (candidates.Length > 0) yield return $"Available: {string.Join("; ", candidates.Select(candidate => candidate.ToString()))}";
    }

    /// <summary>What each source offers of an assembly; nothing when that can't be read, as the failure is reported regardless.</summary>
    private static AssemblyCandidate[] Offered(AssemblyName name)
    {
        try { return Toolchain.Application?.Candidates(name).ToArray() ?? []; }
        catch (Exception error) when (error is IOException or BadImageFormatException or UnauthorizedAccessException) { return []; }
    }

    private static AssemblyName? AssemblyNamed(string text)
    {
        try { return new AssemblyName(text); }
        catch (Exception error) when (error is ArgumentException or FileLoadException) { return null; }
    }
}
