using System.Text.Json.Serialization;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A token estimate: how many tokens a language model is estimated to count in a text, the range a real count is
/// expected to fall in, and the estimator version and family that made it.
/// </summary>
public sealed record TokenEstimate
{
    /// <summary>The estimated number of tokens.</summary>
    [JsonPropertyName("estimate")]
    public required long Estimate { get; init; }

    /// <summary>The low end of the range a real count is expected to fall in.</summary>
    [JsonPropertyName("low")]
    public required long Low { get; init; }

    /// <summary>The high end of the range a real count is expected to fall in.</summary>
    [JsonPropertyName("high")]
    public required long High { get; init; }

    /// <summary>The estimator version that made the estimate.</summary>
    [JsonPropertyName("estimator")]
    public required string Estimator { get; init; }

    /// <summary>The family the estimate is for, such as <c>o200k</c>.</summary>
    [JsonPropertyName("family")]
    public required string Family { get; init; }
}

/// <summary>
/// Which token estimator version to estimate with, and which of its families. The version is never implicit, so an
/// estimate pinned to one is the same in every release.
/// </summary>
/// <param name="Estimator">The estimator version, one of <see cref="Tokens.Estimators"/>.</param>
/// <param name="Family">The family to estimate for, or <see langword="null"/> for the version's default.</param>
public sealed record TokenSettings(string Estimator, string? Family = null);
