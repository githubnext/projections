using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

public sealed partial class Request
{
    /// <summary>
    /// Estimates how many tokens a language model counts in <paramref name="text"/>, with the estimator version and
    /// family the definition's <c>tokens</c> names (<paramref name="family"/> overrides its family). A definition
    /// without a token estimator is an error: the version is never implicit, so an extraction's estimates are the same
    /// in every release.
    /// </summary>
    /// <exception cref="InvalidOperationException">The definition names no token estimator.</exception>
    /// <exception cref="ArgumentException">The version or family is unknown.</exception>
    public TokenEstimate EstimateTokens(string text, string? family = null)
    {
        var settings = Projection.Definition["tokens"] as JsonObject;
        if (StringOf(settings?["estimator"]) is not { Length: > 0 } estimator)
        {
            throw new InvalidOperationException(
                Messages.Say(Messages.TokensNeedEstimator, ("function", nameof(EstimateTokens))));
        }

        return Tokens.Estimate(text, new TokenSettings(estimator, family ?? StringOf(settings?["family"])));
    }

    private static string? StringOf(JsonNode? node) =>
        node is JsonValue value && value.TryGetValue<string>(out var text) ? text : null;
}
