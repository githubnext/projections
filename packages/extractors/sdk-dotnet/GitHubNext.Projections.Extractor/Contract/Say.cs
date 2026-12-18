using System.Text;

namespace GitHubNext.Projections.Extractor;

internal static partial class Messages
{
    /// <summary>
    /// A shared message with each <c>{placeholder}</c> filled, in one pass, as every SDK fills them: a value is never
    /// read for placeholders of its own, and a placeholder with no value stays as written.
    /// </summary>
    internal static string Say(string template, params ReadOnlySpan<(string Name, string Value)> values)
    {
        var said = new StringBuilder(template.Length);
        var at = 0;
        while (at < template.Length)
        {
            var open = template.IndexOf('{', at);
            var close = open < 0 ? -1 : template.IndexOf('}', open + 1);
            if (close < 0)
            {
                break;
            }

            said.Append(template, at, open - at);
            var name = template.AsSpan(open + 1, close - open - 1);
            var filled = false;
            foreach (var (placeholder, value) in values)
            {
                if (name.SequenceEqual(placeholder))
                {
                    said.Append(value);
                    filled = true;
                    break;
                }
            }

            if (!filled)
            {
                said.Append(template, open, close - open + 1);
            }

            at = close + 1;
        }

        return said.Append(template, at, template.Length - at).ToString();
    }
}
