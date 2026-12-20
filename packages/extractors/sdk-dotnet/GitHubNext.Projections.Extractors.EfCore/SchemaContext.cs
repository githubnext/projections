using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.EfCore;

/// <summary>
/// What the schema's stages share: the application's EF Core model, the graph they draw, and the limitations the
/// extraction reports. A stage reads <see cref="Model"/> and draws into <see cref="Graph"/>; a convention added before
/// or after the built-in's stages does the same.
/// </summary>
public sealed class SchemaContext
{
    /// <summary>A context for <paramref name="model"/>, with nothing drawn yet.</summary>
    /// <param name="model">The application's EF Core model, as <see cref="EfCoreSchema.ReadModel"/> reads it.</param>
    public SchemaContext(SchemaModel model)
    {
        ArgumentNullException.ThrowIfNull(model);
        Model = model;
    }

    /// <summary>The application's EF Core model.</summary>
    public SchemaModel Model { get; }

    /// <summary>
    /// The graph the stages draw. The built-in's items are in the namespaces <see cref="EfCoreSchema.Reserved"/> names;
    /// an extension draws its own with <see cref="Graph.Draw"/>.
    /// </summary>
    public Graph Graph { get; } = new(EfCoreSchema.Reserved);

    /// <summary>What the extraction doesn't represent, reported in its metadata.</summary>
    public IList<string> Limitations { get; } = [];

    /// <summary>The extraction the stages drew: a <c>database/v0</c> one, with the limitations in its metadata.</summary>
    public Extraction ToExtraction()
    {
        var extraction = Graph.ToExtraction(EfCoreSchema.Schema);
        if (Limitations.Count > 0)
        {
            extraction.Metadata = new JsonObject { ["limitations"] = new JsonArray([.. Limitations.Select(limitation => JsonValue.Create(limitation))]) };
        }

        return extraction;
    }

    /// <summary>
    /// Connects <paramref name="from"/> to <paramref name="to"/> with a relationship of <paramref name="kind"/>, as the
    /// built-in draws a structural link: its ID <c>edge:</c>, the kind and both ends as JSON, no data.
    /// </summary>
    /// <param name="kind">What the link is, such as <c>contains</c>.</param>
    /// <param name="from">The ID of the entity it starts at.</param>
    /// <param name="to">The ID of the entity it ends at.</param>
    /// <returns>The relationship's ID.</returns>
    public string Link(string kind, string from, string to) =>
        Graph.Connect(new Relationship
        {
            Id = EfCoreSchema.LinkId(kind, from, to),
            Kind = kind,
            From = from,
            To = to,
            Data = new JsonObject(),
            Confidence = Confidence.Authoritative,
        });

    /// <summary>
    /// Adds the built-in's entity <paramref name="id"/>: an authoritative one, without evidence, as the helper draws it.
    /// </summary>
    /// <param name="id">Its ID.</param>
    /// <param name="kind">Its kind, such as <c>table</c>.</param>
    /// <param name="label">How it reads.</param>
    /// <param name="data">Its data.</param>
    /// <returns>Its ID.</returns>
    public string Add(string id, string kind, string label, JsonObject data) =>
        Graph.Add(new Entity
        {
            Id = id,
            Kind = kind,
            Label = label,
            Data = data,
            Confidence = Confidence.Authoritative,
            Evidence = [],
        });

    /// <summary><paramref name="names"/> as a JSON array of strings.</summary>
    internal static JsonArray Strings(IEnumerable<string> names) => new([.. names.Select(name => JsonValue.Create(name))]);
}
