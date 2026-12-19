namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A pass of a composition failed: <see cref="PassName"/> names it, and the inner exception is its failure.
/// </summary>
public sealed class PassFailedException : Exception
{
    /// <summary>The pass <paramref name="passName"/> failed with <paramref name="innerException"/>.</summary>
    /// <param name="passName">The pass that failed.</param>
    /// <param name="innerException">Its failure.</param>
    public PassFailedException(string passName, Exception innerException)
        : base($"The pass `{passName}` failed: {innerException?.Message}", innerException)
    {
        PassName = passName;
    }

    /// <summary>The pass that failed.</summary>
    public string PassName { get; }
}
