using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// The fact kinds a reader types, each as its class: a library's are its generated <c>Kinds</c> with the shared ones
/// (<see cref="SharedFacts.Kinds"/>). Composing kinds returns a new set.
/// </summary>
internal sealed class FactKinds
{
    private readonly Dictionary<string, Kind> _kinds;

    private FactKinds(Dictionary<string, Kind> kinds) => _kinds = kinds;

    /// <summary>No kinds: a reader that reads every fact as an <see cref="UnknownFact"/>.</summary>
    public static FactKinds Empty { get; } = new([]);

    /// <summary>The kinds named, in no order.</summary>
    public IEnumerable<string> Names => _kinds.Keys;

    /// <summary>These kinds and <paramref name="kind"/>, read as <typeparamref name="T"/>.</summary>
    /// <param name="kind">The kind's name.</param>
    /// <param name="requiresId">Whether a fact of the kind must have an ID, which other facts refer to it by.</param>
    public FactKinds With<T>(string kind, bool requiresId)
        where T : Fact =>
        new(new Dictionary<string, Kind>(_kinds, StringComparer.Ordinal)
        {
            [kind] = new(typeof(T), requiresId),
        });

    /// <summary>These kinds and every one of <paramref name="other"/>.</summary>
    public FactKinds With(FactKinds other)
    {
        ArgumentNullException.ThrowIfNull(other);
        var kinds = new Dictionary<string, Kind>(_kinds, StringComparer.Ordinal);
        foreach (var (name, kind) in other._kinds)
        {
            kinds[name] = kind;
        }

        return new(kinds);
    }

    /// <summary>
    /// <paramref name="raw"/> as its kind's class, or an <see cref="UnknownFact"/> for a kind these don't name; a
    /// fact a known kind's schema rejects is an error naming it, as is one that isn't an object with a kind.
    /// </summary>
    internal Fact Read(JsonObject? raw, int index)
    {
        if (raw?["kind"] is not JsonValue kindValue || !kindValue.TryGetValue<string>(out var kind) || kind.Length == 0)
        {
            throw new FormatException($"Fact {index} has no kind");
        }

        if (!_kinds.TryGetValue(kind, out var known))
        {
            return new UnknownFact(kind, raw);
        }

        Fact fact;
        try
        {
            fact = (Fact)raw.Deserialize(known.Type, FactJson.Options)!;
        }
        catch (JsonException error)
        {
            throw new FormatException($"Fact {index}, a {kind}, isn't one: {error.Message}", error);
        }

        try
        {
            fact.Check();
        }
        catch (ArgumentException error)
        {
            throw new FormatException($"Fact {index}, a {kind}, isn't one: {error.Message}", error);
        }

        if (known.RequiresId && fact.Id is null)
        {
            throw new FormatException($"Fact {index}, a {kind}, has no id, which other facts refer to it by");
        }

        return fact;
    }

    private sealed record Kind(Type Type, bool RequiresId);
}
