using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>A request or an extraction decoded into the SDK's types and encoded again.</summary>
internal static class RoundTripFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var value = testCase["value"]?.ToJsonString() ?? "null";
        return testCase["message"]?.GetValue<string>() == "request"
            ? JsonSerializer.SerializeToNode(Request.Read(value))
            : JsonSerializer.SerializeToNode(JsonSerializer.Deserialize<Extraction>(value));
    }
}
