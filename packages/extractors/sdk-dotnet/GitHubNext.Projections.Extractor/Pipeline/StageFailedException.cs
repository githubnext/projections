namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A stage of a composition failed: <see cref="StageName"/> names it, and the inner exception is its failure.
/// </summary>
public sealed class StageFailedException : Exception
{
    /// <summary>The stage <paramref name="stageName"/> failed with <paramref name="innerException"/>.</summary>
    /// <param name="stageName">The stage that failed.</param>
    /// <param name="innerException">Its failure.</param>
    public StageFailedException(string stageName, Exception innerException)
        : base($"The stage `{stageName}` failed: {innerException?.Message}", innerException)
    {
        StageName = stageName;
    }

    /// <summary>The stage that failed.</summary>
    public string StageName { get; }
}
