namespace GitHubNext.Projections.Extractor;

/// <summary>
/// An extraction as the protocol writes it: its schema a domain schema, its items checked for their basic shape and in
/// order of ID, as the other SDKs and the Engine order them.
/// </summary>
internal static class Normalization
{
    internal static void Normalize(Extraction extraction)
    {
        if (extraction.Schema is null || !extraction.Schema.Contains('/', StringComparison.Ordinal))
        {
            throw new ArgumentException(Messages.Say(
                Messages.SchemaNotDomain,
                ("defaultSchema", Words.Quoted(Contract.DefaultSchema)),
                ("schema", Words.Quoted(extraction.Schema))));
        }

        extraction.Entities = Sorted(extraction.Entities, "entities", "entity", entity => entity?.Id, Fields<Entity>(("kind", entity => entity.Kind), ("label", entity => entity.Label)));
        extraction.Relationships = Sorted(
            extraction.Relationships,
            "relationships",
            "relationship",
            relationship => relationship?.Id,
            Fields<Relationship>(("kind", relationship => relationship.Kind), ("from", relationship => relationship.From), ("to", relationship => relationship.To)));
        var seen = new Dictionary<string, string>(StringComparer.Ordinal);
        var items = extraction.Entities.Select(entity => (entity.Id, Name: Named(Words.Quoted(entity.Label), entity.Evidence)))
            .Concat(extraction.Relationships.Select(relationship => (relationship.Id, Name: Named(
                relationship.Label is null
                    ? $"{Words.Quoted(relationship.From)} \u2192 {Words.Quoted(relationship.To)}"
                    : Words.Quoted(relationship.Label),
                relationship.Evidence))));
        foreach (var (id, name) in items)
        {
            if (seen.TryGetValue(id, out var first))
            {
                throw new ArgumentException(Messages.Say(Messages.DuplicateId, ("id", Words.Quoted(id)), ("first", first), ("second", name)));
            }

            seen[id] = name;
        }
    }

    /// <summary>
    /// An item as a duplicate ID's message names it, as the Engine does: its <paramref name="name"/>, and where its first
    /// evidence is.
    /// </summary>
    internal static string Named(string name, List<Evidence>? evidence)
    {
        // Evidence is the runner's to check: a malformed one names nothing, rather than failing here.
        if (evidence is not [{ Source: not null } first, ..])
        {
            return name;
        }

        return first.Location is null ? $"{name} ({first.Source})" : $"{name} ({first.Source}:{first.Location.Line})";
    }

    private static (string Name, Func<T, string?> Of)[] Fields<T>(params (string Name, Func<T, string?> Of)[] fields) => fields;

    /// <summary><paramref name="items"/> checked and in order of ID: UTF-16 code units, the Engine's order.</summary>
    private static List<T> Sorted<T>(List<T>? items, string field, string item, Func<T?, string?> id, (string Name, Func<T, string?> Of)[] required)
        where T : class
    {
        if (items is null)
        {
            throw new ArgumentException(Messages.Say(Messages.ItemsNotCollection, ("field", field), ("kind", "null")));
        }

        foreach (var (each, index) in items.Select((each, index) => (each, index)))
        {
            if (each is null)
            {
                throw new ArgumentException(Messages.Say(Messages.ItemNotObject, ("field", field), ("key", Request.Number(index)), ("kind", "null")));
            }

            if (id(each) is not { Length: > 0 } identifier)
            {
                var article = Words.Article(item);
                throw new ArgumentException(Messages.Say(
                    Messages.ItemIdNotString,
                    ("item", char.ToUpperInvariant(article[0]) + article[1..]),
                    ("id", Words.Quoted(id(each)))));
            }

            foreach (var (name, of) in required)
            {
                if (of(each) is null)
                {
                    throw new ArgumentException(Messages.Say(Messages.ItemNeedsField, ("item", item), ("id", Words.Quoted(identifier)), ("field", name)));
                }
            }
        }

        return [.. items.OrderBy(each => id(each), StringComparer.Ordinal)];
    }
}
