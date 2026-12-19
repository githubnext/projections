using System.Globalization;
using System.Text;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// An extractor's entry point: <c>return Extractor.Main(request => …);</c>. It reads the request on stdin, runs the
/// extractor, and writes its extraction (finished: items checked and in order, the subject's presence filled in, the
/// warnings beside it) on stdout. Every error is a failure report on stdout, with the warnings so far: an
/// <see cref="ExtractorFailedException"/> (<see cref="Fail"/>) as it says, any other with its messages as its summary
/// (<see cref="Summary"/>). Its message goes to stderr, the run's log, and the extractor exits with status 1.
/// </summary>
public static class Extractor
{
    /// <summary>Runs <paramref name="extract"/> as the extractor and returns the process's exit code.</summary>
    /// <param name="extract">The extractor.</param>
    /// <param name="keepReceivedJson">
    /// Whether the request keeps its JSON as it was received (<see cref="Request.ReceivedJson" />), for an extractor that
    /// gives it to a tool it runs.
    /// </param>
    public static int Main(Func<Request, Extraction> extract, bool keepReceivedJson = false)
    {
        ArgumentNullException.ThrowIfNull(extract);
        return MainAsync(request => Task.FromResult(extract(request)), keepReceivedJson).GetAwaiter().GetResult();
    }

    /// <summary>Runs <paramref name="extract"/> as the extractor and returns the process's exit code.</summary>
    /// <param name="extract">The extractor.</param>
    /// <param name="keepReceivedJson">
    /// Whether the request keeps its JSON as it was received (<see cref="Request.ReceivedJson" />), for an extractor that
    /// gives it to a tool it runs.
    /// </param>
    public static async Task<int> MainAsync(Func<Request, Task<Extraction>> extract, bool keepReceivedJson = false)
    {
        ArgumentNullException.ThrowIfNull(extract);
        using var stdout = Console.OpenStandardOutput();
        return await RunAsync(extract, () => Request.ReadStdin(keepReceivedJson), stdout, Console.Error).ConfigureAwait(false);
    }

    /// <summary>
    /// Runs <paramref name="extract"/> as <see cref="MainAsync"/> does, on the request <paramref name="read"/> reads,
    /// writing to <paramref name="stdout"/> and <paramref name="stderr"/>, and returns the exit code.
    /// </summary>
    internal static async Task<int> RunAsync(
        Func<Request, Task<Extraction>> extract,
        Func<Request> read,
        Stream stdout,
        TextWriter stderr)
    {
        Request? request = null;
        try
        {
            request = read();
            var extraction = request.Finish(await extract(request).ConfigureAwait(false));
            request.Write(extraction, stdout);
            return 0;
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            // A stage's failure arrives wrapped in its stage's; the report is the failure's, stderr says which stage.
            var failure = Failure(error) ?? Fail(Summary(error));
            // The log has all of it first: the exception's type, message, inner exceptions and stack. A stream whose
            // reader has gone can't take what goes to it, and that mustn't stop the other or replace the failure.
            try
            {
                Error(stderr, Shown(error));
            }
            catch (IOException)
            {
            }

            try
            {
                Request.WriteJson(Request.Report(failure, request?.Warnings ?? []), stdout);
            }
            catch (IOException)
            {
            }

            return 1;
        }
    }

    /// <summary>
    /// A failure's summary for <paramref name="error"/>: its message, then each inner exception's, outermost first, each
    /// once, joined with <c>: </c> as the other SDKs join an error's chain, and cut as <see cref="Bounded"/> cuts it; the
    /// shared words when they say nothing. A wrapper that repeats its inner exception's message after <c>: </c> says only
    /// its own words. An exception that holds a failed tool (<see cref="ToolFailedException"/>), or may, says only the
    /// SDK's own words: which stage failed (<see cref="StageFailedException"/>) and which tool failed and its exit code,
    /// as the Rust SDK's <c>Failure</c> does. Any other message in it, an <see cref="AggregateException"/>'s among them,
    /// could repeat what the tool was given or wrote, and the summary is shared beyond the run's log, which keeps it.
    /// </summary>
    internal static string Summary(Exception error)
    {
        var (held, complete) = FailedToolIn(error);
        var guarded = held is not null || !complete;
        var parts = new List<string>();
        var named = false;
        var at = error;
        for (var depth = 0; at is not null && depth < Limits.MaxFailureCauses; depth++, at = at.InnerException)
        {
            var message = at switch
            {
                ToolFailedException failed => ToolSummary(failed),
                StageFailedException stage => string.Create(CultureInfo.InvariantCulture, $"The stage `{stage.StageName}` failed"),
                _ when guarded => "",
                // Its message holds each of its exceptions': the chain ends with it.
                AggregateException => MessageOf(at).Trim(),
                _ => OwnWords(MessageOf(at).Trim(), at.InnerException),
            };
            if (message.Length > 0 && !parts.Contains(message, StringComparer.Ordinal))
            {
                parts.Add(message);
            }

            if (at is ToolFailedException)
            {
                named = true;
                break;
            }

            // Said, its message holds each of its exceptions'; held back, the chain goes on to a stage within it.
            if (at is AggregateException && !guarded)
            {
                break;
            }
        }

        if (!named && held is not null && !parts.Contains(ToolSummary(held), StringComparer.Ordinal))
        {
            parts.Add(ToolSummary(held));
        }

        // What the extractor was doing, as its author said, leads.
        if (PurposeIn(error, held) is { } purpose)
        {
            parts.Insert(0, string.Create(CultureInfo.InvariantCulture, $"{purpose} failed"));
        }

        return parts.Count == 0 ? Messages.ExtractorFailed : Bounded(WellFormed(string.Join(": ", parts)));
    }

    /// <summary>
    /// The <see cref="ToolException.Purpose" /> of the failed tool <paramref name="held" />, else of the first tool error
    /// in <paramref name="error"/>'s chain of inner exceptions.
    /// </summary>
    private static string? PurposeIn(Exception error, ToolFailedException? held)
    {
        if (held is not null)
        {
            return held.Purpose;
        }

        var at = error;
        for (var depth = 0; at is not null && depth < Limits.MaxFailureCauses; depth++, at = at.InnerException)
        {
            if (at is ToolException tool)
            {
                return tool.Purpose;
            }
        }

        return null;
    }

    /// <summary>
    /// The first failed tool <paramref name="error"/> holds, through its inner exceptions and an
    /// <see cref="AggregateException"/>'s, and whether the search finished within <see cref="Limits.MaxFailureExceptions"/>
    /// exceptions: past that, or behind inner exceptions that can't be read, one may be held unseen.
    /// </summary>
    private static (ToolFailedException? Held, bool Complete) FailedToolIn(Exception error)
    {
        var seen = new HashSet<Exception>(ReferenceEqualityComparer.Instance);
        var pending = new Queue<Exception>([error]);
        while (pending.TryDequeue(out var at))
        {
            if (!seen.Add(at))
            {
                continue;
            }

            if (seen.Count > Limits.MaxFailureExceptions)
            {
                return (null, false);
            }

            if (at is ToolFailedException failed)
            {
                return (failed, true);
            }

            if (!InnerOf(at, pending))
            {
                return (null, false);
            }
        }

        return (null, true);
    }

    /// <summary>
    /// Queues <paramref name="error"/>'s inner exceptions, an <see cref="AggregateException"/>'s each, else its one;
    /// false when reading them throws, so what they hold can't be known.
    /// </summary>
    private static bool InnerOf(Exception error, Queue<Exception> pending)
    {
        try
        {
            if (error is AggregateException aggregate)
            {
                foreach (var inner in aggregate.InnerExceptions)
                {
                    pending.Enqueue(inner);
                }
            }
            else if (error.InnerException is { } inner)
            {
                pending.Enqueue(inner);
            }

            return true;
        }
        catch (Exception unreadable) when (unreadable is not OutOfMemoryException)
        {
            return false;
        }
    }

    /// <summary>
    /// What a failed tool says in a summary: which tool it was and its exit code; that a tool failed, for one made
    /// without them.
    /// </summary>
    private static string ToolSummary(ToolFailedException failed) =>
        string.IsNullOrEmpty(failed.Tool)
            ? ToolFailedException.Unnamed
            : string.Create(CultureInfo.InvariantCulture, $"{failed.Tool} exited with exit code {failed.ExitCode}");

    /// <summary>
    /// <paramref name="message"/> without <paramref name="inner"/>'s message when it repeats it, alone or after
    /// <c>: </c>: the chain says it next.
    /// </summary>
    private static string OwnWords(string message, Exception? inner)
    {
        var said = inner is null ? "" : MessageOf(inner).Trim();
        if (said.Length == 0)
        {
            return message;
        }

        if (string.Equals(message, said, StringComparison.Ordinal))
        {
            return "";
        }

        var repeated = ": " + said;
        return message.EndsWith(repeated, StringComparison.Ordinal) ? message[..^repeated.Length].TrimEnd() : message;
    }

    /// <summary>
    /// <paramref name="error"/>'s message; nothing when reading it throws, as an override of <see cref="Exception.Message"/>
    /// can, so the failure is still reported.
    /// </summary>
    private static string MessageOf(Exception error)
    {
        try
        {
            // An override can return null.
            return error.Message ?? "";
        }
        catch (Exception unreadable) when (unreadable is not OutOfMemoryException)
        {
            return "";
        }
    }

    /// <summary>
    /// <paramref name="error"/> as the log shows it, with its type, inner exceptions and stack; its message when that
    /// can't be had, as an override of <see cref="Exception.ToString"/> can throw.
    /// </summary>
    private static string Shown(Exception error)
    {
        try
        {
            return error.ToString();
        }
        catch (Exception unshown) when (unshown is not OutOfMemoryException)
        {
            return MessageOf(error);
        }
    }

    /// <summary>
    /// <paramref name="text"/> with a lone surrogate, which JSON can't write, as U+FFFD, as <see cref="Rune"/> decodes it.
    /// </summary>
    private static string WellFormed(string text)
    {
        var formed = new StringBuilder(text.Length);
        foreach (var character in text.EnumerateRunes())
        {
            formed.Append(character.ToString());
        }

        return formed.ToString();
    }

    /// <summary>
    /// <paramref name="text"/> when it has at most <see cref="Limits.MaxSummaryChars"/> characters, else at most that
    /// many of them followed by an ellipsis. A cut inside a word keeps none of that word: a URL cut before its
    /// <c>@host</c> would keep credentials no redaction can recognise. A word ends at Unicode White_Space, where the
    /// runner's redaction ends a URL.
    /// </summary>
    private static string Bounded(string text)
    {
        List<Rune> characters = [.. text.EnumerateRunes()];
        if (characters.Count <= Limits.MaxSummaryChars)
        {
            return text;
        }

        var end = Limits.MaxSummaryChars;
        while (end > 0 && !Rune.IsWhiteSpace(characters[end]))
        {
            end--;
        }

        var kept = new StringBuilder();
        foreach (var character in characters.Take(end))
        {
            kept.Append(character.ToString());
        }

        return $"{kept.ToString().TrimEnd()}…";
    }

    /// <summary>The <see cref="ExtractorFailedException"/> <paramref name="error"/> is or wraps, if any.</summary>
    internal static ExtractorFailedException? Failure(Exception? error)
    {
        for (; error is not null; error = error.InnerException)
        {
            if (error is ExtractorFailedException failure)
            {
                return failure;
            }
        }

        return null;
    }

    /// <summary>
    /// The failure to throw when the extractor fails for <paramref name="summary"/>, the first error it found being
    /// <paramref name="first"/>: <c>throw Extractor.Fail("The build failed with 2 errors", first);</c>.
    /// </summary>
    public static ExtractorFailedException Fail(string summary, Diagnostic? first = null) => new(summary, first);

    /// <summary>Writes <c>error: message</c> to <paramref name="stderr"/>, bounded as the runner reads it.</summary>
    private static void Error(TextWriter stderr, string message)
    {
        var line = $"error: {message}";
        var bytes = Encoding.UTF8.GetBytes(line);
        if (bytes.Length > Contract.MaxErrorBytes)
        {
            var kept = Encoding.UTF8.GetString(bytes, 0, Contract.MaxErrorBytes).TrimEnd('\uFFFD');
            // A word the cut falls inside is left out: a URL cut before its `@host` would keep credentials the runner's
            // redaction can't recognise.
            var end = kept.Length;
            if (end < line.Length && !char.IsWhiteSpace(line[end]))
            {
                while (end > 0 && !char.IsWhiteSpace(kept[end - 1]))
                {
                    end--;
                }
            }

            line = kept[..end].TrimEnd();
        }

        stderr.WriteLine(line);
    }
}
