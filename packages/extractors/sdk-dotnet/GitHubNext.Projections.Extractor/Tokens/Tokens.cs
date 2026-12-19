namespace GitHubNext.Projections.Extractor;

/// <summary>
/// Token estimates: a port of the reference estimator (packages/tokens), which every SDK's estimates match. A version's
/// weight table decides everything an estimate depends on, and a version never changes, so an estimate pinned to one
/// is the same in every release.
/// </summary>
public static class Tokens
{
    /// <summary>The token estimator versions this SDK ships, oldest first.</summary>
    public static IReadOnlyList<string> Estimators => TokenEstimator.Versions;

    /// <summary>
    /// Estimates how many tokens a language model counts in <paramref name="text"/>, with the estimator version (and
    /// family) <paramref name="settings"/> names: the estimate, the range a real count is expected to fall in, and the
    /// version and family that made it. <see cref="Request.EstimateTokens"/> takes the settings from the definition's
    /// <c>tokens</c>.
    /// </summary>
    /// <exception cref="ArgumentException">The version or family is unknown.</exception>
    public static TokenEstimate Estimate(string text, TokenSettings settings)
    {
        ArgumentNullException.ThrowIfNull(text);
        ArgumentNullException.ThrowIfNull(settings);
        var table = TokenEstimator.Of(settings.Estimator);
        var column = table.Family(settings.Family);
        var pieces = TokenPieces.Split(text, table);
        var empty = text.Length == 0;
        var estimate = Rounded(pieces, column, empty);
        var (low, high) = column.Range is { } range ? Scaled(estimate, range) : Spanned(table, column, pieces, empty);
        return new TokenEstimate
        {
            Estimate = estimate,
            Low = low,
            High = high,
            Estimator = table.Version,
            Family = column.Name,
        };
    }

    /// <summary>
    /// The pieces a version's pre-tokenizer splits <paramref name="text"/> into, each with the tables it reads and at
    /// what lengths: the shared cases'.
    /// </summary>
    internal static IReadOnlyList<(string Text, IReadOnlyList<(string Table, int Length)> Terms)> Pieces(string text, string version)
    {
        var table = TokenEstimator.Of(version);
        string[] names = [.. TokenClasses.FixedTables, .. table.Scripts];
        return
        [
            .. TokenPieces.Split(text, table).Select(piece =>
                (piece.Text, (IReadOnlyList<(string, int)>)[.. piece.Terms.Select(term => (names[term.Table], term.Length))])),
        ];
    }

    /// <summary>What a piece of <paramref name="length"/> costs: nothing when empty, its entry, or the last entry and <c>beyond</c> per character past it.</summary>
    private static long Cost(TokenCosts costs, int length)
    {
        if (length == 0)
        {
            return 0;
        }

        if (length <= costs.Lengths.Length)
        {
            return costs.Lengths[length - 1];
        }

        return costs.Lengths[^1] + (costs.Beyond * (length - costs.Lengths.Length));
    }

    /// <summary>The pieces' costs in a column, rounded to the nearest token; at least one unless the text is empty.</summary>
    private static long Rounded(List<Piece> pieces, TokenFamily column, bool empty)
    {
        if (empty)
        {
            return 0;
        }

        var milli = pieces.SelectMany(piece => piece.Terms).Sum(term => Cost(column.Costs[term.Table], term.Length));
        return Math.Max(1, (milli + (TokenConstants.MilliPerToken / 2)) / TokenConstants.MilliPerToken);
    }

    /// <summary>A measured range around an estimate: the low end rounded down but at least one token for any text, the high end up.</summary>
    private static (long Low, long High) Scaled(long estimate, TokenRange range) => (
        Math.Max(estimate * range.Low / TokenConstants.MilliPerToken, Math.Min(estimate, 1)),
        ((estimate * range.High) + TokenConstants.MilliPerToken - 1) / TokenConstants.MilliPerToken);

    /// <summary>The range of a family that spans others: from the lowest to the highest end of their ranges.</summary>
    private static (long Low, long High) Spanned(TokenEstimator table, TokenFamily column, List<Piece> pieces, bool empty)
    {
        var ranges = (column.Spans ?? []).Select(name =>
        {
            var spanned = table.Family(name);
            var range = spanned.Range
                ?? throw new InvalidDataException($"token estimator {table.Version}: {name} has no range");
            return Scaled(Rounded(pieces, spanned, empty), range);
        }).ToList();
        return (ranges.Min(range => range.Low), ranges.Max(range => range.High));
    }
}
