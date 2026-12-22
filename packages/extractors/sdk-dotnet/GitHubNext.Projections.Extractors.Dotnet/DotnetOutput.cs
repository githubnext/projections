using System.Globalization;
using System.Text;
using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>Whether a line of a build's output reports an error, a warning or neither.</summary>
internal enum LineKind
{
    /// <summary>An error line.</summary>
    Error,

    /// <summary>A warning line.</summary>
    Warning,

    /// <summary>Any other line.</summary>
    Other,
}

/// <summary>
/// What a failed <c>dotnet build</c>, <c>restore</c> or <c>publish</c> said, errors first, and what the failed helper said,
/// its summary first. MSBuild writes errors and warnings as they happen and a large project's analyzers can write
/// thousands of warnings after its first error, so the end of its output, which a failure otherwise keeps, can hold only
/// warnings.
/// </summary>
internal static class DotnetOutput
{
    /// <summary>Bytes of the rewritten output at most: inside the 3 KiB a failure shows, so it is shown whole rather than cut to its end.</summary>
    internal const int Budget = 2800;

    /// <summary>Of <see cref="Budget" />, the bytes the error lines may take; the tail gets the rest.</summary>
    internal const int Errors = 2000;

    /// <summary>Bytes kept of one very long line.</summary>
    internal const int Line = 600;

    /// <summary>The stderr line that precedes the helper's stack trace (<c>Constants.TraceMarker</c> in the helper).</summary>
    internal const string TraceMarker = "Projections.Dotnet trace:";

    /// <summary>
    /// The stderr line that precedes the helper's failure summary, the last thing it writes (<c>Constants.FailureMarker</c>
    /// in the helper).
    /// </summary>
    internal const string FailureMarker = "Projections.Dotnet failure:";

    /// <summary>
    /// Where a cut of the helper's output says the whole of it is (<c>WHOLE_ERROR</c> in <c>dotnet-support</c>): the run's
    /// log, which the CLI's failure names, outside CI the file it writes the run's whole error to.
    /// </summary>
    internal const string WholeError = "the whole error is in the run's log";

    /// <summary>What a failed helper reports, before the type of the exception it failed with.</summary>
    internal const string HelperFailedSummary = "The .NET helper failed";

    /// <summary>The characters besides letters and digits an exception's type name has (namespace, generic, nested).</summary>
    private const string TypeNameMarks = "._`+";

    /// <summary>
    /// Leads the output of the failed helper in <paramref name="error" />'s chain with the summary it wrote of its
    /// exception (<see cref="SummaryFirst" />), when it wrote one.
    /// </summary>
    internal static Exception HelperSummaryFirst(Exception error) =>
        Chains.Rewritten(error, failure => SummaryFirst(StderrOf(failure)) is { } shown ? Chains.Saying(failure, failure.Stdout, shown) : null);

    /// <summary>
    /// The failure to throw for the failed helper in <paramref name="error" />'s chain: reported by its exception's type,
    /// never its message (<see cref="HelperFailed(string)" />), with the first line of its summary as the first error,
    /// once what it said, its summary first and without credentials, is written to <paramref name="diagnostics" /> for the
    /// run's log; when that leaves lines out, all it said goes there first, so the whole error is where it says.
    /// When the helper wrote no summary, the requirement <paramref name="error" /> says this machine doesn't meet
    /// (<see cref="Dotnet.Reported" />), else that the helper failed, its first error <paramref name="error" />'s message
    /// without credentials.
    /// </summary>
    internal static Exception HelperFailure(Exception error, TextWriter diagnostics)
    {
        // The first line of the summary itself, as it is shown: a trace without a summary has no exception to report.
        var first = Chains.Failure(error) is { } failure && Sections(StderrOf(failure)) is { } sections
            ? Written(sections.Summary).Select(Shown).FirstOrDefault(line => line.Trim().Length > 0)
            : null;
        if (first is null)
        {
            var redacted = Redacted(error);
            return Chains.Requirement(redacted) is not null
                ? Dotnet.Reported(redacted)
                : Extractor.Extractor.Fail(HelperStopped, redacted.Message);
        }

        if (Chains.Failure(error) is { } helper && Summarized(StderrOf(helper)) is { Omitted: > 0 })
        {
            DotnetHelper.Diagnose(diagnostics, StderrOf(helper));
        }

        DotnetHelper.Diagnose(diagnostics, Redacted(HelperSummaryFirst(error)).Message);
        return Extractor.Extractor.Fail(HelperFailed(first), new Diagnostic { Message = first });
    }

    /// <summary>The summary of a helper that failed without writing the summary of an exception.</summary>
    internal const string HelperStopped = "The .NET helper failed before it could say why: the run's log says how";

    /// <summary>
    /// What a helper that failed with an exception whose summary's first line is <paramref name="first" /> reports: the
    /// exception's type, never its message.
    /// </summary>
    internal static string HelperFailed(string first)
    {
        var separator = first.IndexOf(": ", StringComparison.Ordinal);
        var type = separator < 0 ? "" : first[..separator];
        if (type.Length == 0 || !type.EnumerateRunes().All(TypeNameRune))
        {
            return HelperFailedSummary;
        }

        return $"{HelperFailedSummary} with {type}";
    }

    /// <summary>
    /// Whether <paramref name="rune" /> can be in an exception's type name as a failure names it: a letter or a number,
    /// as Rust's <c>char::is_alphanumeric</c> counts them, a combining mark (which a type name can have), or one of
    /// <see cref="TypeNameMarks" />.
    /// </summary>
    private static bool TypeNameRune(Rune rune) =>
        Rune.GetUnicodeCategory(rune) switch
        {
            UnicodeCategory.UppercaseLetter
            or UnicodeCategory.LowercaseLetter
            or UnicodeCategory.TitlecaseLetter
            or UnicodeCategory.ModifierLetter
            or UnicodeCategory.OtherLetter
            or UnicodeCategory.LetterNumber
            or UnicodeCategory.DecimalDigitNumber
            or UnicodeCategory.OtherNumber
            or UnicodeCategory.NonSpacingMark
            or UnicodeCategory.SpacingCombiningMark => true,
            _ => rune.IsAscii && TypeNameMarks.Contains((char)rune.Value, StringComparison.Ordinal),
        };

    /// <summary>
    /// The helper's failure summary (each exception's type and message, and the assembly and version a failed load
    /// requested), then as much of the stack trace before it as fits, then how many lines were left out, including what
    /// the application wrote before the trace, and that the whole error is in the run's log (<see cref="WholeError" />);
    /// <see langword="null" /> when <paramref name="stderr" /> has no summary. The helper writes the summary last, so it
    /// survives a failure keeping only the end of a long output; a trace long enough to cut its own marker from that end
    /// leaves only trace before the summary.
    /// </summary>
    internal static string? SummaryFirst(string stderr) => Summarized(stderr)?.Text;

    /// <summary><see cref="SummaryFirst" />, and how many lines it left out.</summary>
    private static (string Text, int Omitted)? Summarized(string stderr)
    {
        if (Sections(stderr) is not var (application, trace, summary))
        {
            return null;
        }

        var lines = Written(summary).Concat(Written(trace)).ToList();
        var summarized = Written(summary).Count();
        var text = new StringBuilder();
        var length = 0;
        var shown = 0;
        for (var index = 0; index < lines.Count; index++)
        {
            var line = Shown(lines[index]);
            var bytes = Text.Bytes(line);
            // The summary is kept whole within the budget; the trace only while room is left for the count.
            var room = index < summarized ? Budget : Budget - 100;
            if (shown > 0 && length + bytes + 1 > room)
            {
                break;
            }

            text.Append(line).Append('\n');
            length += bytes + 1;
            shown++;
        }

        var omitted = lines.Count - shown + Written(application).Count();
        if (omitted > 0)
        {
            var plural = omitted == 1 ? "line" : "lines";
            text.Append(CultureInfo.InvariantCulture, $"[{omitted} more {plural} of output omitted; {WholeError}]\n");
        }

        return (text.ToString(), omitted);
    }

    /// <summary>
    /// Everything the failed <c>dotnet</c> command in <paramref name="error" />'s chain said, its stdout then its stderr,
    /// rather than the end of it its message keeps, which can start past its first error: for telling why it failed.
    /// <paramref name="error" />'s message when the command said nothing or none failed.
    /// </summary>
    internal static string SaidInFull(Exception error)
    {
        // Its message keeps only the end of the output, which can start past the first error.
        if (Chains.Failure(error) is { } failure && (!failure.Stdout.IsEmpty || !failure.Stderr.IsEmpty))
        {
            return $"{Text.Decoded(failure.Stdout)}\n{StderrOf(failure)}";
        }

        return error.Message;
    }

    /// <summary>
    /// Rewrites the output of the failed <c>dotnet</c> command in <paramref name="error" />'s chain to
    /// <see cref="ErrorsFirst" />, when it reported any error lines, else to all it said without credentials
    /// (<see cref="Redacted" />).
    /// </summary>
    internal static Exception Abridged(Exception error) =>
        Chains.Rewritten(error, failure =>
            ErrorsFirst($"{Text.Decoded(failure.Stdout)}\n{StderrOf(failure)}") is { } shown
                ? Chains.Saying(failure, ReadOnlyMemory<byte>.Empty, shown)
                : WithoutCredentials(failure));

    /// <summary>
    /// Rewrites the output of the failed <c>dotnet</c> command in <paramref name="error" />'s chain without the
    /// credentials of any URL it wrote (a package feed's), so its message, which the log and the failure report show,
    /// doesn't carry them. Tell why it failed from <paramref name="error" /> itself.
    /// </summary>
    internal static Exception Redacted(Exception error) => Chains.Rewritten(error, WithoutCredentials);

    /// <summary>
    /// <paramref name="output" />'s distinct error lines (<c>error CS0103: …</c>, <c>error NETSDK1147: …</c>,
    /// <c>error NU1301: …</c>, MSBuild's <c>error : …</c>) first, then how many errors, warnings and other lines were left
    /// out, then its last lines; <see langword="null" /> when it reported no error.
    /// </summary>
    internal static string? ErrorsFirst(string output)
    {
        var seen = new HashSet<string>(StringComparer.Ordinal);
        // MSBuild repeats each error and warning in its summary.
        var lines = Text.Lines(output)
            .Select(line => line.TrimEnd())
            .Where(line => line.Trim().Length > 0 && seen.Add(line.Trim()))
            .ToList();
        var kinds = lines.Select(Kind).ToList();
        var errors = Enumerable.Range(0, lines.Count).Where(index => kinds[index] == LineKind.Error).ToList();
        if (errors.Count == 0)
        {
            return null;
        }

        var shown = new HashSet<int>();
        var head = new List<string>();
        var used = 0;
        foreach (var index in errors)
        {
            var line = Text.Cut(WithoutCredentials(lines[index].Trim()), Line);
            var bytes = Text.Bytes(line);
            if (head.Count > 0 && used + bytes + 1 > Errors)
            {
                break;
            }

            used += bytes + 1;
            head.Add(line);
            shown.Add(index);
        }

        var tail = new List<string>();
        for (var index = lines.Count - 1; index >= 0; index--)
        {
            if (shown.Contains(index))
            {
                continue;
            }

            var line = Text.Cut(WithoutCredentials(lines[index].Trim()), Line);
            var bytes = Text.Bytes(line);
            if (used + bytes + 1 > Budget - 100)
            {
                break;
            }

            used += bytes + 1;
            tail.Add(line);
            shown.Add(index);
        }

        tail.Reverse();
        int Omitted(LineKind wanted) => Enumerable.Range(0, lines.Count).Count(index => !shown.Contains(index) && kinds[index] == wanted);
        var counts = new[]
        {
            (Count: Omitted(LineKind.Error), One: "more error", Many: "more errors"),
            (Count: Omitted(LineKind.Warning), One: "warning", Many: "warnings"),
            (Count: Omitted(LineKind.Other), One: "other line", Many: "other lines"),
        }
            .Where(count => count.Count > 0)
            .Select(count => string.Create(CultureInfo.InvariantCulture, $"{count.Count} {(count.Count == 1 ? count.One : count.Many)}"))
            .ToList();
        var text = new StringBuilder(string.Join('\n', head)).Append('\n');
        if (counts.Count > 0)
        {
            var last = counts[^1];
            var rest = counts[..^1];
            var counted = rest.Count == 0 ? last : $"{string.Join(", ", rest)} and {last}";
            text.Append($"[{counted} omitted]\n");
        }

        foreach (var line in tail)
        {
            text.Append(line).Append('\n');
        }

        return text.ToString();
    }

    /// <summary>Whether <paramref name="line" /> reports an error, a warning or neither, by the first marker it has.</summary>
    internal static LineKind Kind(string line) => (Marker(line, "error"), Marker(line, "warning")) switch
    {
        ({ } error, { } warning) when warning < error => LineKind.Warning,
        ({ }, _) => LineKind.Error,
        (null, { }) => LineKind.Warning,
        (null, null) => LineKind.Other,
    };

    /// <summary>
    /// Where <paramref name="word" /> marks a diagnostic in <paramref name="line" />: at its start or after a <c>:</c>,
    /// then an optional code (<c>CS0103</c>, <c>NU1301</c>, <c>MSB4018</c>, or an application's own, such as
    /// <c>MissingVersion</c> or <c>ERR_CONFIG</c>: a capital, then letters, digits and underscores) and a <c>:</c>.
    /// </summary>
    internal static int? Marker(string line, string word)
    {
        var from = 0;
        while (true)
        {
            var at = line.IndexOf(word, from, StringComparison.Ordinal);
            if (at < 0)
            {
                return null;
            }

            from = at + word.Length;
            // Spans, so a line with many words that aren't markers isn't copied for each.
            var before = line.AsSpan(0, at).TrimEnd();
            if (!(before.IsEmpty || before[^1] == ':'))
            {
                continue;
            }

            var rest = line.AsSpan(from).TrimStart();
            var length = 0;
            while (length < rest.Length && (char.IsAsciiLetterOrDigit(rest[length]) || rest[length] == '_'))
            {
                length++;
            }

            var code = rest[..length];
            var coded = code.IsEmpty || char.IsAsciiLetterUpper(code[0]);
            if (coded && rest[length..].TrimStart() is [':', ..])
            {
                return at;
            }
        }
    }

    /// <summary><paramref name="text" /> without the credentials of any URL in it (<c>https://user:token@host/…</c>).</summary>
    internal static string WithoutCredentials(string text)
    {
        var from = 0;
        while (true)
        {
            var found = text.IndexOf("://", from, StringComparison.Ordinal);
            if (found < 0)
            {
                return text;
            }

            var host = found + 3;
            var end = host;
            // The authority ends at its path, query or fragment, as a URL parser ends it.
            while (end < text.Length && text[end] is not ('/' or '?' or '#') && !char.IsWhiteSpace(text[end]))
            {
                end++;
            }

            var at = text.AsSpan(host, end - host).LastIndexOf('@');
            if (at >= 0)
            {
                text = text.Remove(host, at + 1);
            }

            from = host;
        }
    }

    /// <summary>
    /// <paramref name="failure" /> as if it had written its output without any URL's credentials;
    /// <see langword="null" /> when there were none.
    /// </summary>
    private static ToolFailedException? WithoutCredentials(ToolFailedException failure)
    {
        var stdout = Text.Decoded(failure.Stdout);
        var shownStdout = WithoutCredentials(stdout);
        var shownStderr = WithoutCredentials(StderrOf(failure));
        if (shownStdout == stdout && shownStderr == Text.Decoded(failure.Stderr))
        {
            return null;
        }

        return Chains.Saying(failure, Encoding.UTF8.GetBytes(shownStdout), shownStderr);
    }

    /// <summary>What the failed tool wrote to stderr, as the tool runner keeps its end: from the start of a line.</summary>
    internal static string StderrOf(ToolFailedException failure) => Text.Decoded(failure.Stderr);

    /// <summary>
    /// What the helper wrote before its trace, its trace, and its failure's summary, in <paramref name="stderr" />;
    /// <see langword="null" /> when it wrote no summary.
    /// </summary>
    private static (string Application, string Trace, string Summary)? Sections(string stderr)
    {
        // Each marker is a line of its own: one quoted inside a message is the message's.
        stderr = "\n" + stderr.Replace("\r\n", "\n", StringComparison.Ordinal);
        var failureLine = $"\n{FailureMarker}\n";
        var marker = stderr.LastIndexOf(failureLine, StringComparison.Ordinal);
        if (marker < 0)
        {
            return null;
        }

        var before = stderr[..marker];
        var summary = stderr[(marker + failureLine.Length)..];
        var traceLine = $"\n{TraceMarker}\n";
        var traced = before.LastIndexOf(traceLine, StringComparison.Ordinal);
        var (application, trace) = traced < 0 ? ("", before) : (before[..traced], before[(traced + traceLine.Length)..]);
        return (application, trace, summary);
    }

    /// <summary>A line of the helper's failure as it is shown: without credentials, and cut to <see cref="Line" />.</summary>
    private static string Shown(string line) => Text.Cut(WithoutCredentials(line.TrimEnd()), Line);

    /// <summary>The lines of <paramref name="text" /> that aren't blank.</summary>
    private static IEnumerable<string> Written(string text) => Text.Lines(text).Where(line => line.Trim().Length > 0);
}
