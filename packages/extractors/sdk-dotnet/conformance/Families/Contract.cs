using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>A contract constant by its name in the contract (<c>maxWarnings</c>): the value this SDK uses.</summary>
internal static class ContractFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var name = testCase["name"]!.GetValue<string>();
        var field = typeof(Contract).GetField(char.ToUpperInvariant(name[0]) + name[1..], BindingFlags.Public | BindingFlags.Static)
            ?? throw new InvalidOperationException($"this SDK has no constant {name}");
        return JsonSerializer.SerializeToNode(field.GetValue(null));
    }
}
