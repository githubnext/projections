using System.Collections;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// The facts of one document, each typed by its kind (docs/contracts/facts.md): a stage looks facts up by kind
/// (<see cref="OfKind{T}"/>) or by ID (<see cref="ById"/>). Kinds the reader doesn't know are kept as
/// <see cref="UnknownFact"/>s, so a document read and written back is unchanged.
/// </summary>
internal sealed class Facts : IReadOnlyList<Fact>
{
    private readonly List<Fact> _facts;
    private readonly Dictionary<string, Fact> _byId;

    private Facts(List<Fact> facts, Dictionary<string, Fact> byId)
    {
        _facts = facts;
        _byId = byId;
    }

    /// <summary>
    /// The facts of <paramref name="document"/>, each a class of <paramref name="kinds"/> or an
    /// <see cref="UnknownFact"/>. Two facts with one ID, a fact without a kind and one its kind's schema rejects are
    /// errors.
    /// </summary>
    public static Facts Read(FactsDocument document, FactKinds kinds)
    {
        ArgumentNullException.ThrowIfNull(document);
        ArgumentNullException.ThrowIfNull(kinds);
        if (document.FactsVersion != 0)
        {
            throw new FormatException($"The facts have factsVersion {document.FactsVersion}; this SDK reads 0");
        }

        var facts = new List<Fact>(document.Facts.Count);
        var byId = new Dictionary<string, Fact>(StringComparer.Ordinal);
        foreach (var (raw, index) in document.Facts.Select((raw, index) => (raw, index)))
        {
            var fact = kinds.Read(raw, index);
            if (fact.Id is { } id && !byId.TryAdd(id, fact))
            {
                throw new FormatException($"Two facts have the id {id}: a {byId[id].Kind} and a {fact.Kind}");
            }

            facts.Add(fact);
        }

        return new(facts, byId);
    }

    /// <summary>The facts of the JSON document <paramref name="json"/> (<c>Facts/schemas/facts.json</c>), as <see cref="Read(FactsDocument, FactKinds)"/>.</summary>
    public static Facts Read(string json, FactKinds kinds) =>
        Read(JsonSerializer.Deserialize<FactsDocument>(json, FactJson.Options) ?? throw new FormatException("The facts are null"), kinds);

    /// <inheritdoc/>
    public int Count => _facts.Count;

    /// <inheritdoc/>
    public Fact this[int index] => _facts[index];

    /// <summary>The facts of the kind <typeparamref name="T"/> reads, in document order.</summary>
    public IEnumerable<T> OfKind<T>()
        where T : Fact => _facts.OfType<T>();

    /// <summary>The fact with <paramref name="id"/>, or null.</summary>
    public Fact? ById(string id) => _byId.GetValueOrDefault(id);

    /// <summary>The fact with <paramref name="id"/> when it is a <typeparamref name="T"/>, or null.</summary>
    public T? ById<T>(string id)
        where T : Fact => _byId.GetValueOrDefault(id) as T;

    /// <summary>
    /// Each fact as JSON, in document order: an unknown kind as it was read, a known one with the fields it read and
    /// the ones it didn't know.
    /// </summary>
    public List<JsonObject> Write() =>
        [.. _facts.Select(fact => fact is UnknownFact unknown
            ? (JsonObject)unknown.Raw.DeepClone()
            : JsonSerializer.SerializeToNode(fact, fact.GetType())!.AsObject())];

    /// <inheritdoc/>
    public IEnumerator<Fact> GetEnumerator() => _facts.GetEnumerator();

    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();
}
