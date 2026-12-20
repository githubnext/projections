using System.Text.Json;
using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor.Testing;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A preservation case: the harness over the built-in's extraction and the extension's (<c>again</c> the second time,
/// when the case has it), each read afresh; the IDs the extension adds.
/// </summary>
internal static class PreservationFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var runs = 0;
        var composition = Preservation.Compose(
            () => Read(testCase["builtIn"]),
            () => Read(++runs > 1 && testCase["again"] is { } again ? again : testCase["extended"]));
        return new JsonObject { ["added"] = new JsonArray([.. composition.Added.Select(id => (JsonNode)id)]) };
    }

    private static Extraction Read(JsonNode? extraction) =>
        extraction.Deserialize<Extraction>() ?? throw new InvalidDataException("The case has no extraction");
}
