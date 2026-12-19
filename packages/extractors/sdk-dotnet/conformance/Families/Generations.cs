using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization.Metadata;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>A generations case: the basis, its digest and, with a store, the value stored for the case's path.</summary>
internal static class GenerationsFamily
{
    /// <summary>
    /// Reads a case's request, which names only its generation store, so the protocol's required fields aren't
    /// required here.
    /// </summary>
    private static readonly JsonSerializerOptions PartialRequest = new()
    {
        TypeInfoResolver = new DefaultJsonTypeInfoResolver
        {
            Modifiers = { NothingRequired },
        },
    };

    internal static JsonNode? Answer(JsonObject testCase)
    {
        var parts = testCase["parts"]!.AsObject().ToDictionary(part => part.Key, part => part.Value?.DeepClone(), StringComparer.Ordinal);
        var verbatim = testCase["verbatim"]?.AsArray().Select(name => name!.GetValue<string>()).Prepend("model");
        var basis = Basis.Of(parts, verbatim);
        var answer = new JsonObject
        {
            ["basis"] = new JsonObject(basis.Select(part => KeyValuePair.Create(part.Key, (JsonNode?)part.Value))),
            ["digest"] = Basis.Digest(basis),
        };
        if (testCase["request"] is JsonObject given)
        {
            var request = given.Deserialize<Request>(PartialRequest)!;
            answer["stored"] = Generations.Read(request).Get(testCase["path"]!.GetValue<string>(), basis);
        }

        return answer;
    }

    private static void NothingRequired(JsonTypeInfo typeInfo)
    {
        foreach (var property in typeInfo.Properties)
        {
            property.IsRequired = false;
        }
    }
}
