using System.Text.Json;
using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// The definition's values and the extractions the .NET built-ins read and write, checked as the Rust built-ins checked
/// them, with the same messages.
/// </summary>
internal static class DotnetValues
{
    /// <summary>The characters that separate a path's segments: <c>/</c>, and on Windows also <c>\</c>.</summary>
    private static readonly char[] Separators = OperatingSystem.IsWindows() ? ['/', '\\'] : ['/'];

    /// <summary>How deep the JSON the .NET helper writes, or a snapshot holds, may nest.</summary>
    private const int MaxDepth = 128;

    /// <summary>JSON parsed as the runner parses it: a key given twice is an error rather than the last one winning.</summary>
    private static readonly JsonDocumentOptions Strict = new() { AllowDuplicateProperties = false, MaxDepth = MaxDepth };

    /// <summary>A given extraction read as the runner reads it: a field the protocol doesn't have is an error, not dropped.</summary>
    private static readonly JsonSerializerOptions Given = new() { UnmappedMemberHandling = System.Text.Json.Serialization.JsonUnmappedMemberHandling.Disallow };

    /// <summary>
    /// The extraction <paramref name="value" /> holds (a snapshot, or the empty one of a revision without what the inputs
    /// name), to give as it is, every field kept: one the protocol doesn't have, such as a misspelling, fails rather than
    /// being dropped.
    /// </summary>
    /// <exception cref="JsonException">It has a field the protocol doesn't.</exception>
    internal static Extraction GivenExtraction(JsonNode? value) =>
        value.Deserialize<Extraction>(Given) ?? throw new JsonException("The extraction to give as it is is null");

    /// <summary>Whether the definition's <c>inputs</c> have <paramref name="name" />, whatever its value.</summary>
    internal static bool Has(Request request, string name) => request.Inputs.ContainsKey(name);

    /// <summary>
    /// The definition's <c>inputs.</c><paramref name="name" />, a nonempty string without NULs, or
    /// <paramref name="fallback" /> when it has none (or <see langword="null" />).
    /// </summary>
    /// <exception cref="InvalidOperationException">It isn't such a string, or it is missing without a fallback.</exception>
    internal static string Input(Request request, string name, string? fallback = null)
    {
        if (request.Inputs.TryGetPropertyValue(name, out var value) && value is not null)
        {
            try
            {
                return Text(value, $"inputs.{name}");
            }
            catch (InvalidOperationException error)
            {
                throw InvalidInput(name, error.Message);
            }
        }

        return fallback ?? throw InvalidInput(name, $"inputs.{name} must be a nonempty string");
    }

    /// <summary>The failure of <c>inputs.</c><paramref name="name" /> that isn't a nonempty string, as <paramref name="message" /> says.</summary>
    internal static ExtractorFailedException InvalidInput(string name, string message) =>
        Extractor.Extractor.Fail($"inputs.{name} isn't a nonempty string: set it to one", message);

    /// <summary>
    /// <paramref name="path" />, a path in the project an input names, as the subject checks
    /// (<see cref="Request.SubjectExists" />) name the revision's files: <c>/</c>-separated (<c>\</c> separates too on
    /// Windows), without <c>.</c> and empty segments, so <c>src/./App.csproj</c> is the file <c>src/App.csproj</c>. One
    /// rooted at <c>/</c> or climbing through <c>/..</c> is left as written, and one naming the project itself too, for
    /// the subject check to refuse or accept, quoting it.
    /// </summary>
    /// <exception cref="ExtractorInputException">
    /// The path rules refuse it, quoting it as written: a drive (<c>C:\src\App.csproj</c>) or <c>\..</c> leaving the
    /// repository, on Windows.
    /// </exception>
    internal static string Anchor(Request request, string path)
    {
        if (path.StartsWith('/') || path.Split('/').Contains(".."))
        {
            return path;
        }

        request.RepositoryPath(path);
        var segments = path.Split(Separators).Where(segment => segment is not ("" or ".")).ToList();
        return segments.Count == 0 ? path : string.Join('/', segments);
    }

    /// <summary><paramref name="value" />, which <paramref name="label" /> names, as a nonempty string without NULs.</summary>
    /// <exception cref="InvalidOperationException">It isn't one.</exception>
    internal static string Text(JsonNode? value, string label)
    {
        if (value is not JsonValue scalar || !scalar.TryGetValue<string>(out var text))
        {
            throw new InvalidOperationException($"{label} must be a nonempty string");
        }

        if (string.IsNullOrWhiteSpace(text) || text.Contains('\0', StringComparison.Ordinal))
        {
            throw new InvalidOperationException($"{label} must be a nonempty string without NULs");
        }

        return text;
    }

    /// <summary><paramref name="value" />, which <paramref name="label" /> names, as an array of nonempty strings without NULs.</summary>
    /// <exception cref="InvalidOperationException">It isn't one.</exception>
    internal static List<string> Strings(JsonNode? value, string label)
    {
        if (value is not JsonArray array)
        {
            throw new InvalidOperationException($"{label} must be an array");
        }

        return [.. array.Select(item => Text(item, label))];
    }

    /// <summary>An extraction of <paramref name="schema" /> with no items, and <paramref name="metadata" /> when given.</summary>
    internal static JsonObject Extraction(string schema, JsonObject? metadata = null)
    {
        var extraction = new JsonObject
        {
            ["protocolVersion"] = Contract.ProtocolVersion,
            ["schema"] = schema,
            ["entities"] = new JsonArray(),
            ["relationships"] = new JsonArray(),
        };
        if (metadata is not null)
        {
            extraction["metadata"] = metadata;
        }

        return extraction;
    }

    /// <summary>
    /// <paramref name="value" />, checked as an exported extraction of <paramref name="schema" />: only its transport
    /// envelope, and that each item is an object with an ID and a kind; the runner validates every item.
    /// </summary>
    /// <exception cref="InvalidOperationException">It isn't one.</exception>
    internal static JsonObject Exported(JsonNode? value, string schema)
    {
        if (value is not JsonObject extraction
            || !IsProtocolVersion(extraction["protocolVersion"])
            || !(extraction["schema"] is JsonValue named && named.TryGetValue<string>(out var given) && given == schema)
            || extraction["entities"] is not JsonArray entities
            || extraction["relationships"] is not JsonArray relationships)
        {
            throw new InvalidOperationException($"Exported extraction must have protocolVersion 0, schema {schema}, entities and relationships");
        }

        foreach (var node in entities.Concat(relationships))
        {
            if (node is not JsonObject item)
            {
                throw new InvalidOperationException("Exported item must be an object");
            }

            if (!IsString(item["id"]) || !IsString(item["kind"]))
            {
                throw new InvalidOperationException("Exported item requires id and kind");
            }

            if (item.TryGetPropertyValue("data", out var data) && data is not JsonObject)
            {
                throw new InvalidOperationException("Exported item data must be an object");
            }
        }

        return extraction;
    }

    /// <summary><paramref name="raw" /> parsed as JSON, refusing a key given twice.</summary>
    /// <exception cref="FormatException">It isn't JSON.</exception>
    internal static JsonNode? ParseJson(string raw)
    {
        try
        {
            return JsonNode.Parse(raw, documentOptions: Strict);
        }
        catch (JsonException error)
        {
            throw new FormatException($"Invalid JSON: {error.Message}", error);
        }
    }

    /// <summary>
    /// The JSON file <paramref name="relative" /> of the revision, read as <see cref="Request.ReadText" /> reads it and
    /// parsed, ignoring a leading byte order mark as Node, npm and .NET do.
    /// </summary>
    internal static JsonNode? ReadJson(Request request, string relative)
    {
        var text = request.ReadText(relative);
        try
        {
            return ParseJson(text.StartsWith('\uFEFF') ? text[1..] : text);
        }
        catch (FormatException error)
        {
            throw new ContextException($"Cannot read JSON input {relative}", error);
        }
    }

    /// <summary>Whether <paramref name="value" /> is the protocol's version: the whole number 0, written as such.</summary>
    private static bool IsProtocolVersion(JsonNode? value) =>
        value is JsonValue number && number.GetValueKind() == JsonValueKind.Number && number.ToJsonString() == "0";

    private static bool IsString(JsonNode? value) => value is JsonValue scalar && scalar.GetValueKind() == JsonValueKind.String;
}
