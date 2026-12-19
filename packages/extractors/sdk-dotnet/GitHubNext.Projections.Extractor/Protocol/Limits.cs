namespace GitHubNext.Projections.Extractor;

/// <summary>Sizes the SDK uses that aren't the contract's (those are <see cref="Contract"/>'s).</summary>
internal static class Limits
{
    /// <summary>How much of stdin is read at a time.</summary>
    internal const int ReadChunkBytes = 64 * 1024;

    /// <summary>How many errors deep a failure's summary follows an exception's inner exceptions.</summary>
    internal const int MaxFailureCauses = 16;

    /// <summary>
    /// How many exceptions, through inner exceptions and an <see cref="AggregateException"/>'s, a failure's summary
    /// searches for failed tools whose messages it must not repeat.
    /// </summary>
    internal const int MaxFailureExceptions = 256;

    /// <summary>
    /// The most characters a summary of an uncaught exception keeps, as the other SDKs': a reason is one line someone
    /// reads.
    /// </summary>
    internal const int MaxSummaryChars = 1000;
}
