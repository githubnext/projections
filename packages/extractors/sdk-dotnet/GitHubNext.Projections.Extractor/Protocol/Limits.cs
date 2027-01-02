namespace GitHubNext.Projections.Extractor;

/// <summary>Sizes the SDK uses that aren't the contract's (those are <see cref="Contract"/>'s).</summary>
internal static class Limits
{
    /// <summary>How much of stdin is read at a time.</summary>
    internal const int ReadChunkBytes = 64 * 1024;

    /// <summary>How many errors deep a failure's summary follows an exception's inner exceptions.</summary>
    internal const int MaxFailureCauses = 16;

    /// <summary>
    /// The most characters a summary of an uncaught exception keeps, as the other SDKs': a reason is one line someone
    /// reads.
    /// </summary>
    internal const int MaxSummaryChars = 1000;

    /// <summary>The most messages a failure's words have, as the schemas allow one <c>words</c> list (<c>maxWordsMessages</c>).</summary>
    internal const int MaxWords = 4;
}
