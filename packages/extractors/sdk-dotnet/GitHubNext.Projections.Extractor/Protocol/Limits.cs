namespace GitHubNext.Projections.Extractor;

/// <summary>Sizes the SDK uses that aren't the contract's (those are <see cref="Contract"/>'s).</summary>
internal static class Limits
{
    /// <summary>How much of stdin is read at a time.</summary>
    internal const int ReadChunkBytes = 64 * 1024;
}
