namespace GitHubNext.Projections.Extractor;

/// <summary>
/// What a failure's summary keeps of a message behind a failed tool, with messages shared: the author's words, never the
/// tool's whole message, which ends with what the tool wrote.
/// </summary>
internal static class ToolText
{
    /// <summary>The characters, besides white space, that end the author's words before a tool's whole message.</summary>
    private static readonly char[] Trailing = [':', ';', ',', '-', '(', ' ', '\t', '\n', '\r'];

    /// <summary>
    /// The whole message of the first <see cref="ToolException"/> in <paramref name="error"/>'s chain of inner exceptions
    /// (an aggregate's first), trimmed; empty when there's none.
    /// </summary>
    internal static string WholeMessageIn(Exception error)
    {
        var seen = new HashSet<Exception>(ReferenceEqualityComparer.Instance);
        for (var at = error; at is not null && seen.Count < Limits.MaxFailureCauses && seen.Add(at); at = at.InnerException)
        {
            if (at is ToolException)
            {
                return Extractor.MessageOf(at).Trim();
            }
        }

        return "";
    }

    /// <summary>
    /// <paramref name="message"/> without <paramref name="whole"/>, a failed tool's whole message: cut back to where it
    /// starts, at the message's start or after <c>: </c> or <c>(</c>, wherever it does, then without trailing separators.
    /// A message that quotes only part of what the tool wrote is the author's own text.
    /// </summary>
    internal static string Without(string message, string whole)
    {
        for (var at = whole.Length == 0 ? -1 : message.IndexOf(whole, StringComparison.Ordinal); at >= 0; at = message.IndexOf(whole, at + 1, StringComparison.Ordinal))
        {
            var before = message[..at];
            if (before.Length == 0 || before.EndsWith(": ", StringComparison.Ordinal) || before.EndsWith('('))
            {
                return before.TrimEnd(Trailing).TrimEnd();
            }
        }

        return message;
    }
}
