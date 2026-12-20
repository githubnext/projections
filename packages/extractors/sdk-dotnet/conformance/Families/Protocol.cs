using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A protocol case: the case's request (or its text) read, then its accessors answered, its checks, warnings and
/// failure or extraction run, as an extractor written in C# would.
/// </summary>
internal static class ProtocolFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var text = testCase["stdinText"]?.GetValue<string>() ?? testCase["stdin"]?.ToJsonString() ?? "null";
        var request = Request.Read(text);
        if (testCase["accessors"] is JsonArray accessors)
        {
            var values = new JsonObject();
            foreach (var name in accessors.Select(accessor => accessor!.GetValue<string>()))
            {
                values[name] = Accessor(request, name);
            }

            return values;
        }

        var checkedAnchors = new JsonArray();
        foreach (var check in testCase["checks"]?.AsArray() ?? [])
        {
            var (name, argument) = (check![0]!.GetValue<string>(), check[1]!.GetValue<string>());
            checkedAnchors.Add(name switch
            {
                "subjectExists" => request.SubjectExists(argument),
                "subjectMatches" => request.SubjectMatches(argument),
                _ => throw new InvalidOperationException($"no check {name}"),
            });
        }

        foreach (var warning in testCase["warnings"]?.AsArray() ?? [])
        {
            request.Warn(Diagnostic(warning));
        }

        if (testCase["fail"] is JsonArray fail)
        {
            var first = fail.Count > 1 ? Diagnostic(fail[1]) : null;
            return request.FailureReport(Extractor.Fail(fail[0]!.GetValue<string>(), first));
        }

        if (testCase["result"] is not JsonObject result)
        {
            return checkedAnchors;
        }

        var extraction = request.Finish(FromCase(result));
        using var output = new MemoryStream();
        request.Write(extraction, output);
        return JsonNode.Parse(output.ToArray());
    }

    /// <summary>A case's warning or first error: a message, or a diagnostic's fields.</summary>
    internal static Diagnostic Diagnostic(JsonNode? given) => given switch
    {
        JsonValue message => message.GetValue<string>(),
        _ => given.Deserialize<Diagnostic>() ?? throw new InvalidOperationException("a diagnostic is null"),
    };

    /// <summary>A case's accessor, by its TypeScript name.</summary>
    private static JsonNode? Accessor(Request request, string name) => name switch
    {
        "project" => request.Project,
        "repositoryRoot" => request.RepositoryRoot,
        "root" => request.Root,
        "checkout" => request.Checkout,
        "cacheDirectory" => request.CacheDirectory,
        "id" => request.Id,
        "definition" => request.Definition.DeepClone(),
        "inputs" => request.Inputs.DeepClone(),
        "upstream" => JsonSerializer.SerializeToNode(request.UpstreamExtractions),
        "trusted" => request.Trusted,
        _ => throw new InvalidOperationException($"no accessor {name}"),
    };

    /// <summary>
    /// The extraction a case's result describes, its items keyed by ID listed with those IDs, as an extractor written in
    /// C# would build it.
    /// </summary>
    private static Extraction FromCase(JsonObject result)
    {
        var fields = (JsonObject)result.DeepClone();
        fields["protocolVersion"] ??= Contract.ProtocolVersion;
        fields["schema"] ??= Contract.DefaultSchema;
        foreach (var name in new[] { "entities", "relationships" })
        {
            if (fields[name] is JsonObject keyed)
            {
                var listed = new JsonArray();
                foreach (var (id, item) in keyed.ToList())
                {
                    var each = (JsonObject)item!.DeepClone();
                    each["id"] = id;
                    listed.Add(each);
                }

                fields[name] = listed;
            }
            else if (!fields.ContainsKey(name))
            {
                fields[name] = new JsonArray();
            }
        }

        return fields.Deserialize<Extraction>() ?? throw new InvalidOperationException("the result is null");
    }
}
