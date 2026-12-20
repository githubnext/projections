using System.Globalization;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>A canonical case: its value's canonical text, with the number it names in place of every <c>@nonFinite</c>.</summary>
internal static class CanonicalFamily
{
    private const string NonFinite = "@nonFinite";

    internal static JsonNode? Answer(JsonObject testCase)
    {
        var number = double.Parse(testCase["nonFinite"]?.GetValue<string>() ?? "NaN", CultureInfo.InvariantCulture);
        return CanonicalJson.Write(WithNonFinite(testCase["value"], number));
    }

    /// <summary>The value with <paramref name="number"/>, which JSON can't hold, wherever it holds <c>@nonFinite</c>.</summary>
    private static JsonNode? WithNonFinite(JsonNode? value, double number) => value switch
    {
        JsonValue text when text.TryGetValue<string>(out var written) && written == NonFinite => JsonValue.Create(number),
        JsonArray items => new JsonArray([.. items.Select(item => WithNonFinite(item, number))]),
        JsonObject members => new JsonObject(members.Select(member => KeyValuePair.Create(member.Key, WithNonFinite(member.Value, number)))),
        _ => value?.DeepClone(),
    };
}
