namespace GitHubNext.Projections.Extractor;

/// <summary>
/// Strings in UTF-8 byte order, as the Rust SDK and Python sort paths: code point order, which differs from .NET's
/// ordinal (UTF-16 code unit) order only past the surrogates.
/// </summary>
public sealed class ByteOrder : IComparer<string>
{
    private ByteOrder()
    {
    }

    /// <summary>The comparer.</summary>
    public static ByteOrder Instance { get; } = new();

    /// <inheritdoc/>
    public int Compare(string? x, string? y)
    {
        if (ReferenceEquals(x, y))
        {
            return 0;
        }

        if (x is null || y is null)
        {
            return x is null ? -1 : 1;
        }

        var left = x.EnumerateRunes();
        var right = y.EnumerateRunes();
        while (true)
        {
            var more = left.MoveNext();
            if (more != right.MoveNext())
            {
                return more ? 1 : -1;
            }

            if (!more)
            {
                return 0;
            }

            var order = Comparer<int>.Default.Compare(left.Current.Value, right.Current.Value);
            if (order != 0)
            {
                return order;
            }
        }
    }

}
