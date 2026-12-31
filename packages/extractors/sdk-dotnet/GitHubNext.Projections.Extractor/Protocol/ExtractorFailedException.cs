namespace GitHubNext.Projections.Extractor;

/// <summary>
/// The extractor failed: why (<see cref="Summary"/>) and the first error it found (<see cref="First"/>). Thrown from an
/// extractor (<c>throw Extractor.Fail("The build failed", first)</c>), the entry point writes it as a failure report on
/// stdout, with the warnings reported so far, so the runner names it as the reason rather than a line of stderr.
/// </summary>
public sealed class ExtractorFailedException : Exception
{
    /// <summary>A failure for <paramref name="summary"/>, its first error <paramref name="first"/>.</summary>
    public ExtractorFailedException(string summary, Diagnostic? first = null)
        : base(Text(summary, first))
    {
        if (string.IsNullOrWhiteSpace(summary))
        {
            throw new ArgumentException(Messages.Say(Messages.FailNeedsSummary, ("function", "Extractor.Fail"), ("summary", Words.Quoted(summary))));
        }

        Summary = summary;
        First = first?.Checked("The first error");
    }

    /// <summary>A failure without a summary: use <see cref="ExtractorFailedException(string, Diagnostic?)"/>.</summary>
    public ExtractorFailedException()
        : this("The extractor failed")
    {
    }

    /// <summary>A failure for <paramref name="message"/>, caused by <paramref name="innerException"/>.</summary>
    public ExtractorFailedException(string message, Exception innerException)
        : base(message, innerException)
    {
        Summary = message;
    }

    /// <summary>Why the extractor failed.</summary>
    public string Summary { get; } = "";

    /// <summary>The first error it found, when it has one.</summary>
    public Diagnostic? First { get; }

    /// <summary>
    /// Its summary as the SDKs' messages, in order, when the SDK said it in its own words
    /// (.decisions/0119-producer-words-are-a-catalog-beside-it.md); none for a summary in the extractor's own words.
    /// </summary>
    internal IReadOnlyList<FailureMessage> FailureMessages { get; init; } = [];

    /// <summary>The failure as the extractor's stderr says it: its summary, then its first error.</summary>
    private static string Text(string summary, Diagnostic? first)
    {
        if (first is null)
        {
            return summary;
        }

        var stop = summary.Length > 0 && ".!?:".Contains(summary[^1], StringComparison.Ordinal) ? "" : ".";
        return $"{summary}{stop} First: {first}";
    }
}
