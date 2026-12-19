namespace GitHubNext.Projections.Extractor;

/// <summary>
/// The token estimator's pre-tokenizer, a port of packages/tokens/src/pieces.rs: splits text into the pieces the
/// reference makes, each with the cost terms it reads.
/// </summary>
internal sealed class TokenPieces
{
    private readonly string _text;
    private readonly TokenEstimator _table;

    /// <summary>Where each code point starts in the text, in UTF-16 code units, and then the text's length.</summary>
    private readonly List<int> _starts = [];
    private readonly List<CharClass> _classes = [];
    private readonly List<Piece> _pieces = [];

    private TokenPieces(string text, TokenEstimator table)
    {
        _text = text;
        _table = table;
        var at = 0;
        while (at < text.Length)
        {
            _starts.Add(at);
            // A lone surrogate is a code point of its own, as JavaScript's and the reference's readers take it.
            var pair = char.IsSurrogatePair(text, at);
            _classes.Add(TokenClasses.Classify(pair ? char.ConvertToUtf32(text, at) : text[at], table));
            at += pair ? 2 : 1;
        }

        _starts.Add(text.Length);
    }

    /// <summary>Splits text into the pieces the reference pre-tokenizer makes.</summary>
    internal static List<Piece> Split(string text, TokenEstimator table)
    {
        var splitter = new TokenPieces(text, table);
        splitter.SplitAll();
        return splitter._pieces;
    }

    private void SplitAll()
    {
        var index = 0;
        while (index < _classes.Count)
        {
            index = Next(index);
        }
    }

    /// <summary>Emits the piece at <paramref name="index"/> and returns where the next one starts.</summary>
    private int Next(int index)
    {
        var c = _classes[index];
        if (TokenClasses.IsWhitespace(c))
        {
            return Whitespace(index);
        }

        if (TokenClasses.IsLetter(c))
        {
            return Word(index, index, false);
        }

        if (c == CharClass.Punct && TokenClasses.IsLetter(At(index + 1)))
        {
            return Word(index, index + 1, true);
        }

        return RunPiece(index, index);
    }

    /// <summary>The class at <paramref name="index"/>, or <see langword="null"/> past the end.</summary>
    private CharClass? At(int index) => index < _classes.Count ? _classes[index] : null;

    private int Run(int start, Func<CharClass, bool> belongs)
    {
        var end = start;
        while (end < _classes.Count && belongs(_classes[end]))
        {
            end++;
        }

        return end;
    }

    private string Text(int start, int end) => _text[_starts[start].._starts[end]];

    private void Emit(int start, int end, IEnumerable<Term> terms) =>
        _pieces.Add(new Piece(Text(start, end), [.. terms.Where(term => term.Length > 0)]));

    private int RunPiece(int from, int start)
    {
        var c = _classes[start];
        var end = Run(start, other => other == c);
        var breaksEnd = c == CharClass.Punct ? Run(end, other => other == CharClass.Newline) : end;
        Emit(from, breaksEnd, [new(TokenClasses.RunTable(c), end - start), new(TokenTable.Breaks, breaksEnd - end)]);
        return breaksEnd;
    }

    private int Word(int from, int start, bool prefixed)
    {
        var uppersEnd = Run(start, c => c == CharClass.Upper);
        var end = TokenClasses.IsLower(At(uppersEnd)) ? Run(uppersEnd, c => TokenClasses.IsLower(c)) : uppersEnd;
        var terms = new List<Term>();
        if (prefixed)
        {
            terms.Add(new(TokenTable.Prefix, 1));
        }

        // The script the table's `scripts` lists last among the word's letters.
        var script = -1;
        for (var i = start; i < end; i++)
        {
            script = Math.Max(script, TokenClasses.ScriptOf(_classes[i]));
        }

        if (_table.Common.Contains(Text(start, end)))
        {
            terms.Add(new(TokenTable.Common, 1));
        }
        else if (script >= 0)
        {
            terms.Add(new(TokenClasses.FixedTables.Length + script, end - start));
        }
        else
        {
            terms.AddRange(TokenClasses.WordTerms(uppersEnd - start, end - uppersEnd));
        }

        Emit(from, end, terms);
        return end;
    }

    private int Whitespace(int start)
    {
        var end = Run(start, c => TokenClasses.IsWhitespace(c));
        var lastBreak = _classes.LastIndexOf(CharClass.Newline, end - 1, end - start);
        if (lastBreak >= 0)
        {
            Emit(start, lastBreak + 1, [new(TokenTable.Newlines, lastBreak + 1 - start)]);
            return lastBreak + 1;
        }

        var last = end - 1;
        var blank = _classes[last];
        if (At(end) is not { } next || !TokenClasses.Joins(blank, next))
        {
            Emit(start, end, [new(TokenTable.Spaces, end - start)]);
            return end;
        }

        if (last > start)
        {
            Emit(start, last, [new(TokenTable.Spaces, last - start)]);
        }

        return TokenClasses.IsLetter(next) ? Word(last, end, blank == CharClass.Blank) : RunPiece(last, end);
    }
}
