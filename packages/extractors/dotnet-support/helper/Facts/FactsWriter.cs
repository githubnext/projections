using System.Text.Json;
using System.Text.Json.Nodes;

namespace Projections.Dotnet.Facts;

/// <summary>
/// The facts document the helper writes when <see cref="Constants.OutputVariable"/> asks for facts
/// (docs/contracts/facts.md): the envelope, naming this helper and its release, around every fact a gatherer collected,
/// in the contract's stable order: by kind, then ID, then each fact's canonical JSON, so the same revision gives the
/// same bytes.
/// </summary>
internal static class FactsWriter
{
    public static JsonObject Document(IEnumerable<object> facts)
    {
        var written = facts
            .Select(fact => JsonSerializer.SerializeToNode(fact, fact.GetType())!.AsObject())
            .Select(fact => (Fact: fact, Kind: (string)fact["kind"]!, Id: (string?)fact["id"], Canonical: Canonical(fact)))
            .OrderBy(fact => fact.Kind, StringComparer.Ordinal)
            .ThenBy(fact => fact.Id ?? "", StringComparer.Ordinal)
            .ThenBy(fact => fact.Canonical, StringComparer.Ordinal)
            .Select(fact => (JsonNode)fact.Fact);
        return new JsonObject
        {
            ["factsVersion"] = 0,
            ["gatherer"] = new JsonObject
            {
                ["name"] = Constants.Gatherer,
                ["version"] = Environment.GetEnvironmentVariable(Constants.VersionVariable) is { Length: > 0 } version ? version : "unknown",
            },
            ["facts"] = new JsonArray([.. written]),
        };
    }

    /// <summary>A fact's JSON with every object's keys in ordinal order, which orders facts without an ID.</summary>
    private static string Canonical(JsonNode? node) => node switch
    {
        JsonObject value => "{" + string.Join(",", value.OrderBy(entry => entry.Key, StringComparer.Ordinal)
            .Select(entry => JsonSerializer.Serialize(entry.Key) + ":" + Canonical(entry.Value))) + "}",
        JsonArray items => "[" + string.Join(",", items.Select(Canonical)) + "]",
        null => "null",
        _ => node.ToJsonString(),
    };
}
