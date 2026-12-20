using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>A revision as the runner gives it: the project's files.</summary>
internal static class FilesFamily
{
    internal static JsonNode? Answer(JsonObject testCase) =>
        JsonSerializer.SerializeToNode(Request.Read(testCase["request"]!.ToJsonString()).Files());
}
