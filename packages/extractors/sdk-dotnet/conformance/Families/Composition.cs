using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A composition case: its passes, each recording its name in the run's state (one named <c>fails</c> fails), composed
/// by its operations; the passes' names, or with <c>run</c>, the names the run recorded.
/// </summary>
internal static class CompositionFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var passes = new Passes<List<string>>(Strings(testCase["passes"]).Select(Recording));
        foreach (var operation in testCase["operations"]?.AsArray() ?? [])
        {
            passes = Operate(passes, operation!.AsArray());
        }

        if (testCase["run"]?.GetValue<bool>() != true)
        {
            return Array(passes.Names);
        }

        var ran = new List<string>();
        passes.Run(ran);
        return Array(ran);
    }

    private static Passes<List<string>> Operate(Passes<List<string>> passes, JsonArray operation)
    {
        var name = operation[1]!.GetValue<string>();
        return operation[0]!.GetValue<string>() switch
        {
            "before" => passes.Before(name, Strings(operation[2]).Select(Recording)),
            "after" => passes.After(name, Strings(operation[2]).Select(Recording)),
            "replace" => passes.Replace(name, Recording(operation[2]!.GetValue<string>())),
            "without" => passes.Without(name),
            var other => throw new InvalidDataException($"No composition operation {other}"),
        };
    }

    private static Pass<List<string>> Recording(string name) => new(name, ran =>
    {
        if (name == "fails")
        {
            throw new InvalidOperationException("the pass `fails` ran");
        }

        ran.Add(name);
    });

    private static IEnumerable<string> Strings(JsonNode? names) =>
        names?.AsArray().Select(name => name!.GetValue<string>()) ?? [];

    private static JsonArray Array(IEnumerable<string> names) => [.. names.Select(name => (JsonNode)name)];
}
