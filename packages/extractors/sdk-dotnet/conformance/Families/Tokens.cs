using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// The token estimator's shared cases (packages/schemas/fixtures/token-estimates.json): a case's estimate, and the
/// pieces the pre-tokenizer splits its text into.
/// </summary>
internal static class TokensFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var text = testCase["text"]?.GetValue<string>() ?? "";
        var estimator = testCase["estimator"]?.GetValue<string>() ?? "";
        var settings = new TokenSettings(estimator, testCase["family"]?.GetValue<string>());
        var expected = JsonSerializer.SerializeToNode(Tokens.Estimate(text, settings));
        var pieces = new JsonArray();
        foreach (var (pieceText, terms) in Tokens.Pieces(text, estimator))
        {
            var termsArray = new JsonArray();
            foreach (var (table, length) in terms)
            {
                termsArray.Add(new JsonArray(table, length));
            }

            pieces.Add(new JsonArray(pieceText, termsArray));
        }

        return new JsonObject { ["expected"] = expected, ["pieces"] = pieces };
    }
}
