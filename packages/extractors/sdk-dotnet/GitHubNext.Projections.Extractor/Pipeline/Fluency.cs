using System.Text.Json;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// What an extraction states of its fluency (docs/contracts/fluency.md): the level it writes for each schema and
/// vocabulary it follows that has facts, and the facts of those levels its stages didn't record. <see cref="State"/>
/// works it out from the facts a run recorded (<see cref="IRecordsFacts.Recorded"/>), and <see cref="WriteTo"/> puts
/// it on the extraction.
/// </summary>
public sealed class Fluency
{
    private Fluency(IReadOnlyDictionary<string, long> levels, IReadOnlyList<IReadOnlyList<string>> unrecorded)
    {
        Levels = levels;
        Unrecorded = unrecorded;
    }

    /// <summary>
    /// The level the extraction writes for each schema and vocabulary it follows that has facts, by name: its
    /// <c>fluency</c>. Empty when none has facts, and then the extraction states nothing of its fluency.
    /// </summary>
    public IReadOnlyDictionary<string, long> Levels { get; }

    /// <summary>
    /// The facts of those levels that no stage that ran recorded, its <c>unrecorded</c>: each once, in order of path, key
    /// by key (<see cref="string.CompareOrdinal(string, string)"/>), a path before the longer ones it begins.
    /// </summary>
    public IReadOnlyList<IReadOnlyList<string>> Unrecorded { get; }

    /// <summary>
    /// What an extraction of <paramref name="schema"/>, following <paramref name="vocabularies"/>, states of its fluency
    /// when its stages recorded the facts at <paramref name="recorded"/>: the current level of the schema and each
    /// vocabulary with facts, and every fact of them not recorded. Nothing when none has facts.
    /// </summary>
    /// <param name="schema">The extraction's schema, such as <c>api/v0</c>.</param>
    /// <param name="vocabularies">The vocabularies the extraction follows; none when null.</param>
    /// <param name="recorded">
    /// The facts the stages that ran recorded (<see cref="IRecordsFacts.Recorded"/>), each a path of keys under an item's
    /// <c>data</c>; none when null.
    /// </param>
    /// <returns>What the extraction states, which <see cref="WriteTo"/> puts on it.</returns>
    /// <exception cref="ArgumentException">
    /// A recorded path names no fact of the schema or the vocabularies, which a typo would.
    /// </exception>
    public static Fluency State(
        string schema,
        IEnumerable<string>? vocabularies = null,
        IEnumerable<IReadOnlyList<string>>? recorded = null)
    {
        ArgumentNullException.ThrowIfNull(schema);
        var owners = new HashSet<string>(vocabularies ?? [], StringComparer.Ordinal) { schema };
        var known = Contract.Facts.Where(fact => owners.Contains(fact.Owner)).ToList();
        var ran = recorded?.ToList() ?? [];
        foreach (var path in ran)
        {
            ArgumentNullException.ThrowIfNull(path, nameof(recorded));
            if (!known.Exists(fact => Same(fact.Path, path)))
            {
                throw new ArgumentException(Messages.Say(
                    Messages.FactUnknown,
                    ("fact", JsonSerializer.Serialize(path, Words.Unescaped)),
                    ("schema", schema)));
            }
        }

        var levels = new SortedDictionary<string, long>(StringComparer.Ordinal);
        foreach (var (owner, since, _) in known)
        {
            levels[owner] = levels.TryGetValue(owner, out var level) ? Math.Max(level, since) : since;
        }

        var missing = known.Where(fact => !ran.Exists(path => Same(fact.Path, path))).Select(fact => fact.Path).ToList();
        missing.Sort(ByPath);
        var unrecorded = new List<IReadOnlyList<string>>();
        for (var at = 0; at < missing.Count; at++)
        {
            if (at == 0 || !Same(missing[at - 1], missing[at]))
            {
                unrecorded.Add([.. missing[at]]);
            }
        }

        return new Fluency(levels, unrecorded);
    }

    /// <summary>
    /// Puts what the extraction states of its fluency on <paramref name="extraction"/>: its <c>fluency</c>, and its
    /// <c>unrecorded</c>, each left out when empty.
    /// </summary>
    /// <param name="extraction">The extraction, whose <c>fluency</c> and <c>unrecorded</c> this replaces.</param>
    /// <returns>The extraction.</returns>
    public Extraction WriteTo(Extraction extraction)
    {
        ArgumentNullException.ThrowIfNull(extraction);
        extraction.Fluency = Levels.Count == 0 ? null : new Dictionary<string, long>(Levels, StringComparer.Ordinal);
        extraction.Unrecorded = Unrecorded.Count == 0 ? null : [.. Unrecorded.Select(path => path.ToList())];
        return extraction;
    }

    private static bool Same(string[] left, IReadOnlyList<string> right) =>
        left.Length == right.Count && left.SequenceEqual(right, StringComparer.Ordinal);

    private static int ByPath(string[] left, string[] right)
    {
        for (var at = 0; at < Math.Min(left.Length, right.Length); at++)
        {
            var order = string.CompareOrdinal(left[at], right[at]);
            if (order != 0)
            {
                return order;
            }
        }

        return left.Length.CompareTo(right.Length);
    }
}
