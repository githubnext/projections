using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A fluency case: its stages, each recording its facts, composed by its operations as a composition case's are and
/// run; what the extraction states of its fluency.
/// </summary>
internal static class FluencyFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var stages = new Pipeline<Recording>(Staged(testCase["stages"]));
        foreach (var operation in testCase["operations"]?.AsArray() ?? [])
        {
            stages = Operate(stages, operation!.AsArray());
        }

        var context = new Recording();
        stages.Run(context);
        var vocabularies = testCase["vocabularies"]?.AsArray().Select(vocabulary => vocabulary!.GetValue<string>());
        var fluency = Fluency.State(testCase["schema"]!.GetValue<string>(), vocabularies, context.Recorded);
        var stated = new JsonObject();
        if (fluency.Levels.Count > 0)
        {
            stated["fluency"] = new JsonObject(
                fluency.Levels.Select(level => KeyValuePair.Create(level.Key, (JsonNode?)level.Value)));
        }

        if (fluency.Unrecorded.Count > 0)
        {
            JsonArray unrecorded = [.. fluency.Unrecorded.Select(path => (JsonNode)Strings(path))];
            stated["unrecorded"] = unrecorded;
        }

        return stated;
    }

    private static Pipeline<Recording> Operate(Pipeline<Recording> stages, JsonArray operation)
    {
        var name = operation[1]!.GetValue<string>();
        return operation[0]!.GetValue<string>() switch
        {
            "before" => stages.Before(name, Staged(operation[2])),
            "after" => stages.After(name, Staged(operation[2])),
            "replace" => stages.Replace(name, Staged(operation[2]!.AsObject())),
            "without" => stages.Without(name),
            var other => throw new InvalidDataException($"No composition operation {other}"),
        };
    }

    private static IEnumerable<Stage<Recording>> Staged(JsonNode? stages) =>
        stages?.AsArray().Select(stage => Staged(stage!.AsObject())) ?? [];

    private static Stage<Recording> Staged(JsonObject stage) => new(stage["name"]!.GetValue<string>(), _ => { })
    {
        Facts = [.. stage["facts"]?.AsArray().Select(FactPath) ?? []],
    };

    private static string[] FactPath(JsonNode? path) => [.. path!.AsArray().Select(key => key!.GetValue<string>())];

    private static JsonArray Strings(IEnumerable<string> keys) => [.. keys.Select(key => (JsonNode)key)];

    /// <summary>A context that only records the facts of the stages that ran.</summary>
    private sealed class Recording : IRecordsFacts
    {
        public IList<IReadOnlyList<string>> Recorded { get; } = [];
    }
}
