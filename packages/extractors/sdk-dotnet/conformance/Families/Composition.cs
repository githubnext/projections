using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A composition case: its stages, each recording its name in the run's context (one named <c>fails</c> fails), composed
/// by its operations; the stages' names, or with <c>run</c>, the names the run recorded.
/// </summary>
internal static class CompositionFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var stages = new Pipeline<List<string>>(Strings(testCase["stages"]).Select(Recording));
        foreach (var operation in testCase["operations"]?.AsArray() ?? [])
        {
            stages = Operate(stages, operation!.AsArray());
        }

        if (testCase["run"]?.GetValue<bool>() != true)
        {
            return Array(stages.Names);
        }

        var ran = new List<string>();
        stages.Run(ran);
        return Array(ran);
    }

    private static Pipeline<List<string>> Operate(Pipeline<List<string>> stages, JsonArray operation)
    {
        var name = operation[1]!.GetValue<string>();
        return operation[0]!.GetValue<string>() switch
        {
            "before" => stages.Before(name, Strings(operation[2]).Select(Recording)),
            "after" => stages.After(name, Strings(operation[2]).Select(Recording)),
            "replace" => stages.Replace(name, Recording(operation[2]!.GetValue<string>())),
            "without" => stages.Without(name),
            var other => throw new InvalidDataException($"No composition operation {other}"),
        };
    }

    private static Stage<List<string>> Recording(string name) => new(name, ran =>
    {
        if (name == "fails")
        {
            throw new InvalidOperationException("the stage `fails` ran");
        }

        ran.Add(name);
    });

    private static IEnumerable<string> Strings(JsonNode? names) =>
        names?.AsArray().Select(name => name!.GetValue<string>()) ?? [];

    private static JsonArray Array(IEnumerable<string> names) => [.. names.Select(name => (JsonNode)name)];
}
