namespace GitHubNext.Projections.Extractor;

/// <summary>The token estimator's numbers, each named once.</summary>
internal static class TokenConstants
{
    /// <summary>Token estimates' costs are thousandths of a token, and their ranges per mille of the estimate.</summary>
    internal const long MilliPerToken = 1000;

    /// <summary>The first code point past ASCII.</summary>
    internal const int FirstNonAscii = 0x80;
}

/// <summary>
/// A character's class: a fixed one, or <see cref="Script"/> plus the index of a letter's script in the weight table's
/// <c>scripts</c>.
/// </summary>
internal enum CharClass
{
    Upper,
    Lower,
    Digit,
    Space,
    Blank,
    Newline,
    Punct,
    Cjk,
    Emoji,
    Script,
}

/// <summary>The tables every version has, in order; each script's table follows them, in the order of <c>scripts</c>.</summary>
internal enum TokenTable
{
    Spaces,
    Newlines,
    Lower,
    Capitalized,
    Upper,
    Common,
    Prefix,
    Digits,
    Punct,
    Breaks,
    Cjk,
    Emoji,
}

/// <summary>A cost term: a table, by its index, read at a length.</summary>
internal readonly record struct Term(int Table, int Length)
{
    internal Term(TokenTable table, int length)
        : this((int)table, length)
    {
    }
}

/// <summary>One piece of text and the cost terms it reads.</summary>
internal sealed record Piece(string Text, IReadOnlyList<Term> Terms);

/// <summary>
/// The token estimator's character classes and the decisions its pre-tokenizer makes from them, a port of
/// packages/tokens/src/classes.rs and pieces.rs.
/// </summary>
internal static class TokenClasses
{
    /// <summary>The fixed tables' names, in <see cref="TokenTable"/>'s order.</summary>
    internal static readonly string[] FixedTables =
    [
        "spaces", "newlines", "lower", "capitalized", "upper", "common", "prefix", "digits", "punct", "breaks", "cjk", "emoji",
    ];

    /// <summary>The classes a table's <c>classes</c> ranges name, besides its scripts.</summary>
    internal static readonly Dictionary<string, CharClass> Named = new(StringComparer.Ordinal)
    {
        ["digit"] = CharClass.Digit,
        ["blank"] = CharClass.Blank,
        ["newline"] = CharClass.Newline,
        ["punct"] = CharClass.Punct,
        ["cjk"] = CharClass.Cjk,
        ["emoji"] = CharClass.Emoji,
    };

    /// <summary>The class of the letters of script <paramref name="index"/>.</summary>
    internal static CharClass OfScript(int index) => CharClass.Script + index;

    /// <summary>The index of a letter's script, or -1 for any other class.</summary>
    internal static int ScriptOf(CharClass c) => c >= CharClass.Script ? c - CharClass.Script : -1;

    internal static bool IsLetter(CharClass? c) => c is CharClass.Upper or CharClass.Lower || IsScript(c);

    internal static bool IsLower(CharClass? c) => c is CharClass.Lower || IsScript(c);

    internal static bool IsWhitespace(CharClass? c) => c is CharClass.Space or CharClass.Blank or CharClass.Newline;

    private static bool IsScript(CharClass? c) => c >= CharClass.Script;

    /// <summary>The class of an ASCII character.</summary>
    private static CharClass AsciiClass(int c) => c switch
    {
        >= 'A' and <= 'Z' => CharClass.Upper,
        >= 'a' and <= 'z' => CharClass.Lower,
        >= '0' and <= '9' => CharClass.Digit,
        ' ' => CharClass.Space,
        '\n' or '\r' => CharClass.Newline,
        '\t' or '\v' or '\f' => CharClass.Blank,
        _ => CharClass.Punct,
    };

    /// <summary>A code point's class: ASCII by its rules, anything else by the range holding it, else the <c>other</c> script.</summary>
    internal static CharClass Classify(int code, TokenEstimator table)
    {
        if (code < TokenConstants.FirstNonAscii)
        {
            return AsciiClass(code);
        }

        var ranges = table.Ranges;
        var low = 0;
        var high = ranges.Count;
        while (low < high)
        {
            var middle = (low + high) / 2;
            if (ranges[middle].Last < code)
            {
                low = middle + 1;
            }
            else
            {
                high = middle;
            }
        }

        return low < ranges.Count && ranges[low].First <= code ? ranges[low].Class : table.Other;
    }

    /// <summary>
    /// Whether a blank joins the piece after it, as o200k's pattern joins it: a space joins a word, punctuation, CJK or
    /// emoji (digits take none), and any other blank, such as a tab, joins a word as its prefix.
    /// </summary>
    internal static bool Joins(CharClass blank, CharClass next) => blank switch
    {
        CharClass.Space => IsLetter(next) || next is CharClass.Punct or CharClass.Cjk or CharClass.Emoji,
        CharClass.Blank => IsLetter(next),
        _ => false,
    };

    /// <summary>The table a run of one class reads.</summary>
    internal static TokenTable RunTable(CharClass c) => c switch
    {
        CharClass.Digit => TokenTable.Digits,
        CharClass.Cjk => TokenTable.Cjk,
        CharClass.Emoji => TokenTable.Emoji,
        _ => TokenTable.Punct,
    };

    /// <summary>
    /// A word's ASCII letters by its shape: lowercase, uppercase, capitalized, or an uppercase run before a capitalized
    /// word (<c>HTTPServer</c> costs as <c>HTTP</c> and <c>Server</c>).
    /// </summary>
    internal static Term[] WordTerms(int uppers, int lowers)
    {
        if (uppers == 0)
        {
            return [new(TokenTable.Lower, lowers)];
        }

        if (lowers == 0)
        {
            return [new(TokenTable.Upper, uppers)];
        }

        if (uppers == 1)
        {
            return [new(TokenTable.Capitalized, 1 + lowers)];
        }

        return [new(TokenTable.Upper, uppers - 1), new(TokenTable.Capitalized, 1 + lowers)];
    }
}
