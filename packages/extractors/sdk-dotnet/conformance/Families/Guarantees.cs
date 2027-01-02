using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A guarantees case (decision 0231): a guarantee's value, or a pipeline whose stages, each a name or
/// <c>{name, gives, needs, checks}</c>, record their names as a composition case's do (one named <c>fails</c> fails),
/// composed by its operations; the stages' names once the pipeline is checked, or with <c>run</c>, the names the run
/// recorded. A guarantee a stage <c>checks</c> holds once the stage it names has run.
/// </summary>
internal static class GuaranteesFamily
{
    private const string Separator = "/guarantee/";

    internal static JsonNode? Answer(JsonObject testCase)
    {
        if (testCase["guarantee"] is JsonArray parts)
        {
            return new Guarantee<List<string>>(parts[0]!.GetValue<string>(), parts[1]!.GetValue<string>()).Value;
        }

        var stages = new Pipeline<List<string>>(Stages(testCase["stages"]));
        foreach (var operation in testCase["operations"]?.AsArray() ?? [])
        {
            stages = Operate(stages, operation!.AsArray());
        }

        if (testCase["run"]?.GetValue<bool>() != true)
        {
            stages.Check();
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
            "before" => stages.Before(name, Stages(operation[2])),
            "after" => stages.After(name, Stages(operation[2])),
            "replace" => stages.Replace(name, Recording(operation[2]!)),
            "without" => stages.Without(name),
            var other => throw new InvalidDataException($"No composition operation {other}"),
        };
    }

    private static IEnumerable<Stage<List<string>>> Stages(JsonNode? specs) =>
        specs?.AsArray().Select(spec => Recording(spec!)) ?? [];

    private static Stage<List<string>> Recording(JsonNode spec)
    {
        var name = spec is JsonValue value ? value.GetValue<string>() : spec["name"]!.GetValue<string>();
        var stage = new Stage<List<string>>(name, ran =>
        {
            if (name == "fails")
            {
                throw new InvalidOperationException("the stage `fails` ran");
            }

            ran.Add(name);
        });
        if (spec is not JsonObject declared)
        {
            return stage;
        }

        var checks = declared["checks"]?.AsObject();
        return stage
            .Gives(Values(declared["gives"]).Select(given => Guarantee(given, checks?[given]?.GetValue<string>())))
            .Needs(Values(declared["needs"]).Select(needed => Guarantee(needed, null)));
    }

    /// <summary>The guarantee whose value is <paramref name="value"/>, which holds once <paramref name="ran"/> has run, if given.</summary>
    private static Guarantee<List<string>> Guarantee(string value, string? ran)
    {
        var at = value.IndexOf(Separator, StringComparison.Ordinal);
        if (at < 0)
        {
            throw new InvalidDataException($"{value} isn't a guarantee's value");
        }

        var guarantee = new Guarantee<List<string>>(value[..at], value[(at + Separator.Length)..]);
        if (ran is null)
        {
            return guarantee;
        }

        return guarantee.Checked(names => names.Contains(ran));
    }

    private static IEnumerable<string> Values(JsonNode? values) =>
        values?.AsArray().Select(value => value!.GetValue<string>()) ?? [];

    private static JsonArray Array(IEnumerable<string> names) => [.. names.Select(name => (JsonNode)name)];
}
