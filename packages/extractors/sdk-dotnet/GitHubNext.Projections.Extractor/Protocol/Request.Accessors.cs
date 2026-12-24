using System.Text.Json.Nodes;
using System.Text.Json.Serialization;

namespace GitHubNext.Projections.Extractor;

public sealed partial class Request
{
    /// <summary>The definition's project, relative to the repository's root and <c>/</c>-separated; <c>""</c> for the root.</summary>
    [JsonIgnore]
    public string Project => Repository.Project ?? "";

    /// <summary>The examined revision's root directory (<c>repository.root</c>); an error when the request has none.</summary>
    [JsonIgnore]
    public string RepositoryRoot => Repository.Root is { Length: > 0 } root ? root : throw new InvalidOperationException(Messages.NoRoot);

    /// <summary>The project's directory in the examined revision: read its files here, and give evidence relative to it.</summary>
    [JsonIgnore]
    public string Root => Within(RepositoryRoot, Project);

    /// <summary>The project's directory where its dependencies (<c>node_modules</c>, a NuGet restore) are installed, if anywhere.</summary>
    [JsonIgnore]
    public string? Checkout => Repository.Checkout is { Length: > 0 } checkout ? Within(checkout, Project) : null;

    /// <summary>
    /// The custom extractor's own cache directory for its projection, kept across runs and revisions for what it builds
    /// and downloads, never its extractions; null for a built-in and under container isolation.
    /// </summary>
    [JsonIgnore]
    public string? CacheDirectory => Cache?.Directory is { Length: > 0 } directory ? directory : null;

    /// <summary>The projection's ID.</summary>
    [JsonIgnore]
    public string Id => Projection.Id;

    /// <summary>
    /// The projection's definition. One that declares its reserved forms (<c>reservedForms</c>) holds its inputs as a
    /// writer writes them, which it gives as written: each exact number a JSON number of its text, each escaped key
    /// unescaped.
    /// </summary>
    [JsonIgnore]
    public JsonObject Definition => Projection.Definition["inputs"] is JsonObject inputs && ExactNumbers.Declares(Projection.Definition)
        ? WithInputs(Projection.Definition, inputs)
        : Projection.Definition;

    /// <summary>A copy of <paramref name="definition"/> with each input's value decoded: <c>inputs</c> only names them.</summary>
    private static JsonObject WithInputs(JsonObject definition, JsonObject inputs)
    {
        var copy = definition.DeepClone().AsObject();
        var decoded = new JsonObject();
        foreach (var (name, value) in inputs)
        {
            decoded[name] = ExactNumbers.Decoded(value);
        }

        copy["inputs"] = decoded;
        return copy;
    }

    /// <summary>The definition's <c>inputs</c>, or an empty object.</summary>
    [JsonIgnore]
    public JsonObject Inputs => Definition["inputs"] as JsonObject ?? [];

    /// <summary>Whether the run is trusted (<c>--trust</c>).</summary>
    [JsonIgnore]
    public bool Trusted => Capabilities.Trusted;

    /// <summary>
    /// <paramref name="project"/>'s directory under <paramref name="directory"/>, joined as the other SDKs join it: with
    /// the platform's separator, unless <paramref name="directory"/> ends with one.
    /// </summary>
    private static string Within(string directory, string project)
    {
        if (project.Length == 0)
        {
            return directory;
        }

        var separated = directory.EndsWith('/') || (Path.DirectorySeparatorChar == '\\' && directory.EndsWith('\\'));
        var joined = project.Replace('/', Path.DirectorySeparatorChar);
        return separated ? directory + joined : directory + Path.DirectorySeparatorChar + joined;
    }
}
