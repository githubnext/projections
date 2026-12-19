using System.Text.Json;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// The items a composition's passes draw: each kept once by ID, the first drawn standing, and written in order of ID
/// (<see cref="string.CompareOrdinal(string, string)"/>), so the extraction doesn't depend on the order the passes met
/// them. Entities and relationships share one set of IDs. The graph keeps its own copy of each item: changing an item
/// after drawing it doesn't change the graph.
/// </summary>
public sealed class Graph
{
    private readonly Dictionary<string, Entity> _entities = new(StringComparer.Ordinal);
    private readonly Dictionary<string, Relationship> _relationships = new(StringComparer.Ordinal);

    /// <summary>An empty graph, whose built-in reserves the namespaces <paramref name="reserved"/> for its own items.</summary>
    /// <param name="reserved">The namespaces only the built-in draws in; <see cref="Draw"/> refuses them.</param>
    public Graph(params IEnumerable<string> reserved)
    {
        ArgumentNullException.ThrowIfNull(reserved);
        Reserved = [.. reserved];
    }

    /// <summary>The namespaces the built-in reserves for its own items.</summary>
    public IReadOnlyList<string> Reserved { get; }

    /// <summary>
    /// Draws an extension's entity, whose ID is <c>&lt;namespace&gt;:&lt;key&gt;</c> in a namespace of its own (see
    /// <see cref="ExtensionNamespace"/>), not one the built-in reserves. A built-in's passes use <see cref="Add"/>.
    /// </summary>
    /// <param name="entity">The entity.</param>
    /// <returns>The entity's ID.</returns>
    /// <exception cref="ArgumentException">
    /// Its ID isn't in a namespace, or is in a reserved one, or it lacks an ID, kind or label.
    /// </exception>
    /// <exception cref="InvalidOperationException">A relationship has its ID.</exception>
    public string Draw(Entity entity)
    {
        ArgumentNullException.ThrowIfNull(entity);
        var id = entity.Id ?? "";
        var colon = id.IndexOf(':', StringComparison.Ordinal);
        if (colon < 0)
        {
            throw new ArgumentException(
                $"The entity {ExtensionNamespace.Quoted(id)} needs an ID in a namespace of its own, <namespace>:<key>",
                nameof(entity));
        }

        _ = new ExtensionNamespace(id[..colon], Reserved).Id(id[(colon + 1)..]);
        return Add(entity);
    }

    /// <summary>
    /// Adds an entity with any ID, a reserved namespace's included: what a built-in's passes draw. An extension uses
    /// <see cref="Draw"/>.
    /// </summary>
    /// <param name="entity">The entity.</param>
    /// <returns>The entity's ID.</returns>
    /// <exception cref="ArgumentException">It lacks an ID, kind or label.</exception>
    /// <exception cref="InvalidOperationException">A relationship has its ID.</exception>
    public string Add(Entity entity)
    {
        ArgumentNullException.ThrowIfNull(entity);
        if (string.IsNullOrWhiteSpace(entity.Id) || string.IsNullOrWhiteSpace(entity.Kind) || entity.Label is null)
        {
            throw new ArgumentException("An entity needs an ID, a kind and a label", nameof(entity));
        }

        if (_relationships.ContainsKey(entity.Id))
        {
            throw new InvalidOperationException($"An entity and a relationship share the ID {ExtensionNamespace.Quoted(entity.Id)}");
        }

        _entities.TryAdd(entity.Id, Copy(entity));
        return entity.Id;
    }

    /// <summary>
    /// Connects the entity <paramref name="from"/> to the entity <paramref name="to"/> with a relationship of
    /// <paramref name="kind"/>, whose ID is <see cref="RelationshipId"/>'s.
    /// </summary>
    /// <param name="kind">What the link is, such as <c>contains</c>.</param>
    /// <param name="from">The ID of the entity it starts at.</param>
    /// <param name="to">The ID of the entity it ends at.</param>
    /// <returns>The relationship's ID.</returns>
    /// <exception cref="ArgumentException">The kind or an endpoint is empty.</exception>
    /// <exception cref="InvalidOperationException">
    /// An entity has its ID, or a relationship of another kind or other endpoints does.
    /// </exception>
    public string Connect(string kind, string from, string to) =>
        Connect(new Relationship { Id = RelationshipId(kind, from, to), Kind = kind, From = from, To = to });

    /// <summary>Adds <paramref name="relationship"/>, with its own ID, label, data and evidence.</summary>
    /// <param name="relationship">The relationship.</param>
    /// <returns>The relationship's ID.</returns>
    /// <exception cref="ArgumentException">It lacks an ID, a kind or an endpoint.</exception>
    /// <exception cref="InvalidOperationException">
    /// An entity has its ID, or a relationship of another kind or other endpoints does.
    /// </exception>
    public string Connect(Relationship relationship)
    {
        ArgumentNullException.ThrowIfNull(relationship);
        if (string.IsNullOrWhiteSpace(relationship.Id)
            || string.IsNullOrWhiteSpace(relationship.Kind)
            || string.IsNullOrWhiteSpace(relationship.From)
            || string.IsNullOrWhiteSpace(relationship.To))
        {
            throw new ArgumentException("A relationship needs an ID, a kind and both endpoints", nameof(relationship));
        }

        if (_entities.ContainsKey(relationship.Id))
        {
            throw new InvalidOperationException($"An entity and a relationship share the ID {ExtensionNamespace.Quoted(relationship.Id)}");
        }

        if (_relationships.TryGetValue(relationship.Id, out var existing))
        {
            if (!SameLink(existing, relationship))
            {
                throw new InvalidOperationException(
                    $"The relationship ID {ExtensionNamespace.Quoted(relationship.Id)} identifies two links of other kinds or endpoints");
            }

            return relationship.Id;
        }

        _relationships.Add(relationship.Id, Copy(relationship));
        return relationship.Id;
    }

    /// <summary>The ID of the relationship of <paramref name="kind"/> from one entity to another: <c>kind:from-&gt;to</c>.</summary>
    /// <param name="kind">What the link is.</param>
    /// <param name="from">The ID of the entity it starts at.</param>
    /// <param name="to">The ID of the entity it ends at.</param>
    public static string RelationshipId(string kind, string from, string to)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(kind);
        ArgumentException.ThrowIfNullOrWhiteSpace(from);
        ArgumentException.ThrowIfNullOrWhiteSpace(to);
        return $"{kind}:{from}->{to}";
    }

    /// <summary>A copy of the graph's entities, in order of ID.</summary>
    public IReadOnlyList<Entity> Entities() => Sorted(_entities);

    /// <summary>A copy of the graph's relationships, in order of ID.</summary>
    public IReadOnlyList<Relationship> Relationships() => Sorted(_relationships);

    /// <summary>An extraction of <paramref name="schema"/> holding a copy of the graph's items, in order of ID.</summary>
    /// <param name="schema">The domain schema the extraction follows, such as <c>graph/v0</c>.</param>
    public Extraction ToExtraction(string schema)
    {
        ArgumentException.ThrowIfNullOrWhiteSpace(schema);
        return new Extraction
        {
            ProtocolVersion = Contract.ProtocolVersion,
            Schema = schema,
            Entities = [.. Entities()],
            Relationships = [.. Relationships()],
        };
    }

    private static bool SameLink(Relationship left, Relationship right) =>
        string.Equals(left.Kind, right.Kind, StringComparison.Ordinal)
        && string.Equals(left.From, right.From, StringComparison.Ordinal)
        && string.Equals(left.To, right.To, StringComparison.Ordinal);

    private static List<T> Sorted<T>(Dictionary<string, T> items) =>
        [.. items.OrderBy(item => item.Key, StringComparer.Ordinal).Select(item => Copy(item.Value))];

    private static T Copy<T>(T item) => JsonSerializer.Deserialize<T>(JsonSerializer.SerializeToUtf8Bytes(item))!;
}
