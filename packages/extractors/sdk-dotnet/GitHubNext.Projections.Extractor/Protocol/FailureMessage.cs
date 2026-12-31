using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// One message of a failure's words (.decisions/0119-producer-words-are-a-catalog-beside-it.md): its ID in the extractor
/// SDKs' English catalog (<c>packages/extractors/sdk/messages/en.json</c>), such as <c>sdk.tool-exited</c>, and its
/// arguments, each text or a whole number (an exit code, a byte count), never text a number is written in. Every SDK
/// emits the same for the same failure, beside the summary's English, which this SDK writes as it always has: it formats
/// no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md).
/// </summary>
/// <param name="Id">The message's ID in the catalog.</param>
/// <param name="Args">Its arguments by name, each a <see cref="string"/> or a <see cref="long"/>.</param>
internal sealed record FailureMessage(string Id, IReadOnlyDictionary<string, object> Args)
{
    /// <summary>An extractor that ended with an exception the SDK has no other words for.</summary>
    internal const string ExtractorFailed = "sdk.extractor-failed";

    /// <summary><see cref="ExtractorFailed"/>, with the exception's type (<c>type</c>).</summary>
    internal const string ExtractorFailedWithType = "sdk.extractor-failed-with-type";

    /// <summary>What the extractor was doing when a tool failed, in its author's words (<c>purpose</c>).</summary>
    internal const string PurposeFailed = "sdk.purpose-failed";

    /// <summary>A stage of a composition that failed (<c>stage</c>, its name quoted as the summary quotes it).</summary>
    internal const string CompositionStageFailed = "sdk.composition-stage-failed";

    /// <summary><see cref="CompositionStageFailed"/>, with the exception's type (<c>type</c>).</summary>
    internal const string CompositionStageFailedWithType = "sdk.composition-stage-failed-with-type";

    /// <summary>A tool that didn't start (<c>tool</c>).</summary>
    internal const string ToolNotStarted = "sdk.tool-not-started";

    /// <summary>A tool that exited with an exit code other than 0 (<c>tool</c>, <c>code</c>).</summary>
    internal const string ToolExited = "sdk.tool-exited";

    /// <summary>A tool that failed otherwise, such as by writing stdout that isn't UTF-8 (<c>tool</c>).</summary>
    internal const string ToolFailed = "sdk.tool-failed";

    /// <summary>
    /// A tool that wrote more to stdout than it was allowed: <c>over</c> says which limit, and <c>setting</c> which
    /// setting raises it.
    /// </summary>
    internal const string ToolOutputTooLarge = "sdk.tool-output-too-large";

    /// <summary>The setting of a command that bounds its stdout below the extraction's limit, as this SDK names it.</summary>
    internal const string OutputSetting = nameof(ToolCommand.MaxStdout);

    /// <summary>The message <paramref name="id"/> with <paramref name="args"/>.</summary>
    internal static FailureMessage Of(string id, params (string Name, object Value)[] args) =>
        new(id, args.ToDictionary(arg => arg.Name, arg => arg.Value, StringComparer.Ordinal));

    /// <summary>
    /// It, which ends a summary, also saying the exception's <paramref name="type"/> when there is one;
    /// <see langword="null"/> when it can't.
    /// </summary>
    internal FailureMessage? WithType(string? type)
    {
        if (type is null)
        {
            return this;
        }

        var typed = Id switch
        {
            ExtractorFailed => ExtractorFailedWithType,
            CompositionStageFailed => CompositionStageFailedWithType,
            _ => null,
        };
        return typed is null ? null : new FailureMessage(typed, new Dictionary<string, object>(Args, StringComparer.Ordinal) { ["type"] = type });
    }

    /// <summary>It, each text argument as <paramref name="bounded"/> makes it.</summary>
    internal FailureMessage Bounded(Func<string, string> bounded) =>
        new(Id, Args.ToDictionary(arg => arg.Key, arg => arg.Value is string text ? bounded(text) : arg.Value, StringComparer.Ordinal));

    /// <summary>Its JSON, as a failure report carries it: <c>{"id": …, "args": {…}}</c>.</summary>
    internal JsonObject Json()
    {
        var args = new JsonObject();
        foreach (var (name, value) in Args)
        {
            args[name] = value switch
            {
                string text => JsonValue.Create(text),
                long number => JsonValue.Create(number),
                int number => JsonValue.Create(number),
                _ => throw new InvalidOperationException($"A message's argument {name} is neither text nor a whole number"),
            };
        }

        return new JsonObject { ["id"] = Id, ["args"] = args };
    }
}
