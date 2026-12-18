using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

/// <summary>A domain record as an item's <c>data</c>, which the generated factories in <c>Domains</c> use.</summary>
internal static class DomainData
{
    internal static JsonObject Of<T>(T data) =>
        JsonSerializer.SerializeToNode(data) as JsonObject
        ?? throw new ArgumentException($"{typeof(T).Name} isn't written as a JSON object", nameof(data));
}
