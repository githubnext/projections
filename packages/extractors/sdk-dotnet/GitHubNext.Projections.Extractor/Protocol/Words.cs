using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// How the SDKs name values in their messages: in JSON's terms, so every SDK says the same
/// (packages/schemas/fixtures/sdk/protocol.json).
/// </summary>
internal static class Words
{
    /// <summary>JSON as JavaScript's <c>JSON.stringify</c> writes it: only what JSON requires escaped.</summary>
    internal static readonly JsonSerializerOptions Unescaped = new() { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /// <summary><paramref name="value"/> as JSON, for messages.</summary>
    internal static string Quoted(JsonNode? value) => value is null ? "null" : value.ToJsonString(Unescaped);

    /// <summary><paramref name="value"/> as a JSON string, for messages.</summary>
    internal static string Quoted(string? value) => value is null ? "null" : JsonSerializer.Serialize(value, Unescaped);

    /// <summary><paramref name="noun"/> with its indefinite article.</summary>
    internal static string Article(string noun) => $"{(IsVowel(noun) ? "an" : "a")} {noun}";

    /// <summary>What <paramref name="value"/> is, in JSON's terms: <c>null</c>, <c>a string</c>, <c>an array</c>, …</summary>
    internal static string Described(JsonNode? value) => value switch
    {
        null => "null",
        JsonArray => "an array",
        JsonObject => "an object",
        _ => Article(Kind(value.GetValueKind())),
    };

    private static string Kind(JsonValueKind kind) => kind switch
    {
        JsonValueKind.String => "string",
        JsonValueKind.Number => "number",
        JsonValueKind.True or JsonValueKind.False => "boolean",
        _ => "value",
    };

    private static bool IsVowel(string noun) => noun.Length > 0 && "aeiouAEIOU".Contains(noun[0], StringComparison.Ordinal);
}
