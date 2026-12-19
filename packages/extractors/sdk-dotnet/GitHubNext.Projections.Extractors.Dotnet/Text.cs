using System.Globalization;
using System.Text;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// Text split, measured and cut as the Rust built-ins did, so the budgets and lines of what a failed build or helper
/// said come out the same: lengths in UTF-8 bytes, and lines as Rust's <c>str::lines</c> splits them.
/// </summary>
internal static class Text
{
    /// <summary>
    /// The lines of <paramref name="text" />: split at <c>\n</c>, each without a <c>\r</c> before it, and no empty line
    /// after a final <c>\n</c>.
    /// </summary>
    internal static IEnumerable<string> Lines(string text)
    {
        var start = 0;
        while (start < text.Length)
        {
            var end = text.IndexOf('\n', start);
            if (end < 0)
            {
                yield return text[start..];
                yield break;
            }

            var line = text[start..end];
            yield return line.EndsWith('\r') ? line[..^1] : line;
            start = end + 1;
        }
    }

    /// <summary>The length of <paramref name="text" /> in UTF-8 bytes.</summary>
    internal static int Bytes(string text) => Encoding.UTF8.GetByteCount(text);

    /// <summary><paramref name="text" /> cut to at most <paramref name="maximum" /> UTF-8 bytes, never within a character.</summary>
    internal static string Cut(string text, int maximum)
    {
        if (Bytes(text) <= maximum)
        {
            return text;
        }

        var used = 0;
        var end = 0;
        foreach (var rune in text.EnumerateRunes())
        {
            if (used + rune.Utf8SequenceLength > maximum)
            {
                break;
            }

            used += rune.Utf8SequenceLength;
            end += rune.Utf16SequenceLength;
        }

        return text[..end];
    }

    /// <summary>
    /// <paramref name="text" /> as an unsigned whole number, as Rust parses one: an optional <c>+</c>, then decimal digits
    /// alone; <see langword="null" /> otherwise.
    /// </summary>
    internal static ulong? Unsigned(string text)
    {
        var digits = text.StartsWith('+') ? text[1..] : text;
        return ulong.TryParse(digits, NumberStyles.None, CultureInfo.InvariantCulture, out var value) ? value : null;
    }

    /// <summary>A whole number for a message.</summary>
    internal static string Number(long value) => value.ToString(CultureInfo.InvariantCulture);

    /// <summary>The UTF-8 text of <paramref name="bytes" />, with invalid bytes replaced.</summary>
    internal static string Decoded(ReadOnlyMemory<byte> bytes) => Encoding.UTF8.GetString(bytes.Span);
}
