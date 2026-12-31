using System.Text;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// How deep the runner's matcher nests a scope glob's regular expression
/// (packages/extractors/sdk/src/runner_globs.rs), for <see cref="ScopeGlob"/>'s parser. regex-syntax, its parser,
/// counts a level for each group, alternation, sequence of more than one item, repetition and bracketed class, and for
/// a class's union of more than one member.
/// </summary>
internal static partial class ScopeGlob
{
    /// <summary>
    /// The deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex compiler keeps. A
    /// sequence, class or star inside alternatives nests a level more, so a glob within the alternatives' limit can
    /// still nest past it (<c>{a{a{…},b},b}</c> does at 84 groups).
    /// </summary>
    private const int MaxNesting = 250;

    /// <summary>
    /// What the runner's matcher writes for each token whose writing is fixed: <c>?</c> is <c>[^/]</c>, <c>*</c> is
    /// <c>[^/]*</c>, <c>**/</c> is <c>(?:/?|.*/)</c>, <c>/**/</c> is <c>(?:/|/.*/)</c> and a trailing <c>/**</c> is
    /// <c>/</c> then <c>.*</c>.
    /// </summary>
    private static readonly Dictionary<Kind, Written> Fixed = new()
    {
        [Kind.Any] = new(1, 1),
        [Kind.ZeroOrMore] = new(1, 2),
        [Kind.RecursivePrefix] = new(1, 4),
        [Kind.RecursiveZeroOrMore] = new(1, 4),
        [Kind.RecursiveSuffix] = new(2, 1),
    };

    /// <summary>
    /// What the runner's matcher writes for a token in its regular expression: how many items it adds to the sequence
    /// it's in, and how deep the deepest of them nests.
    /// </summary>
    private readonly record struct Written(int Items, int Nesting);

    /// <summary>How many items the runner's matcher writes for <paramref name="character"/>: its UTF-8 bytes, each one.</summary>
    private static int ByteCount(string character) => Encoding.UTF8.GetByteCount(character);

    /// <summary>
    /// What the runner's matcher writes for <paramref name="token"/>: a literal is its bytes; a class is bracketed, and
    /// a union of its members' bytes when more than one (a range writes its start's bytes and its end's, the last of one
    /// and the first of the other a range); and alternatives are what their parser noted as it closed them.
    /// </summary>
    private static Written WrittenFor(Token token) => token.Kind switch
    {
        Kind.Literal => new(ByteCount(token.Character), 0),
        Kind.Class => new(1, ClassMembers(token.Ranges!) == 1 ? 1 : 2),
        Kind.Alternates => token.Expression,
        _ => Fixed[token.Kind],
    };

    private static int ClassMembers(List<(string From, string To)> ranges) =>
        ranges.Sum(span => span.From == span.To ? ByteCount(span.From) : ByteCount(span.From) + ByteCount(span.To) - 1);

    /// <summary>
    /// How deep <paramref name="tokens"/> nest as the runner's matcher writes them in a sequence, a level more when
    /// that holds more than one item, or null when they write nothing.
    /// </summary>
    private static int? SequenceNesting(List<Token> tokens)
    {
        var (items, nesting) = (0, 0);
        foreach (var token in tokens)
        {
            var each = WrittenFor(token);
            items += each.Items;
            nesting = Math.Max(nesting, each.Nesting);
        }

        if (items == 0)
        {
            return null;
        }
        else if (items == 1)
        {
            return nesting;
        }
        else
        {
            return nesting + 1;
        }
    }

    /// <summary>
    /// What the runner's matcher writes for alternatives of <paramref name="branches"/>: nothing when no branch writes
    /// anything, else a group, holding an alternation of those that do when more than one does.
    /// </summary>
    private static Written AlternatesWritten(List<List<Token>> branches)
    {
        var parts = branches.Select(SequenceNesting).OfType<int>().ToList();
        if (parts.Count == 0)
        {
            return new(0, 0);
        }
        else if (parts.Count == 1)
        {
            return new(1, parts[0] + 1);
        }
        else
        {
            return new(1, parts.Max() + 2);
        }
    }

    /// <summary>
    /// Whether the runner's matcher's regular expression for <paramref name="tokens"/>, the sequence
    /// <c>(?-u)^…$</c>, nests deeper than its parser takes.
    /// </summary>
    private static bool NestsTooDeep(List<Token> tokens) =>
        1 + tokens.Select(token => WrittenFor(token).Nesting).DefaultIfEmpty(0).Max() > MaxNesting;
}
