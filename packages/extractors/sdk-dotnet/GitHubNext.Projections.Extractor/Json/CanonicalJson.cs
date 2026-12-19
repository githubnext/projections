using System.Buffers;
using System.Globalization;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// RFC 8785 canonical JSON, the bytes the Engine hashes: object keys in UTF-16 code-unit order, numbers and strings as
/// JavaScript's <c>JSON.stringify</c> writes them, and no whitespace.
/// </summary>
public static class CanonicalJson
{
    /// <summary>
    /// <paramref name="value"/> as canonical JSON text. A value may also hold a CLR number (<c>JsonValue.Create(2.5)</c>),
    /// written as JSON would read it; a non-finite one (NaN or an infinity), which JSON can't hold, is an error.
    /// </summary>
    /// <exception cref="ArgumentException">The value holds a number that isn't finite.</exception>
    public static string Write(JsonNode? value)
    {
        var text = new StringBuilder();
        WriteNode(text, value);
        return text.ToString();
    }

    /// <summary><paramref name="text"/> as a JSON string, as <c>JSON.stringify</c> writes it, for messages.</summary>
    internal static string Quote(string text)
    {
        var quoted = new StringBuilder(text.Length + 2);
        WriteString(quoted, text);
        return quoted.ToString();
    }

    private static void WriteNode(StringBuilder text, JsonNode? node)
    {
        switch (node)
        {
            case null:
                text.Append("null");
                break;
            case JsonObject members:
                WriteObject(text, members.Select(member => member.Key), key => WriteNode(text, members[key]));
                break;
            case JsonArray items:
                WriteArray(text, items, item => WriteNode(text, item));
                break;
            case JsonValue value:
                WriteValue(text, value);
                break;
            default:
                throw new ArgumentException($"{node.GetType().Name} isn't a JSON value", nameof(node));
        }
    }

    private static void WriteValue(StringBuilder text, JsonValue value)
    {
        if (value.TryGetValue<JsonElement>(out var element))
        {
            WriteElement(text, element);
            return;
        }

        switch (value.GetValue<object>())
        {
            case string written:
                WriteString(text, written);
                break;
            case bool truth:
                text.Append(truth ? "true" : "false");
                break;
            case double number:
                WriteNumber(text, number);
                break;
            case float number when !float.IsFinite(number):
                WriteNumber(text, number);
                break;
            default:
                WriteElement(text, AsElement(value));
                break;
        }
    }

    /// <summary>Any other CLR value as System.Text.Json writes it, read back, so a number is read as JSON reads it.</summary>
    private static JsonElement AsElement(JsonValue value)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer))
        {
            value.WriteTo(writer);
        }

        using var document = JsonDocument.Parse(buffer.WrittenMemory);
        return document.RootElement.Clone();
    }

    private static void WriteElement(StringBuilder text, JsonElement element)
    {
        switch (element.ValueKind)
        {
            case JsonValueKind.Null:
                text.Append("null");
                break;
            case JsonValueKind.True:
                text.Append("true");
                break;
            case JsonValueKind.False:
                text.Append("false");
                break;
            case JsonValueKind.String:
                WriteString(text, element.GetString()!);
                break;
            case JsonValueKind.Number:
                WriteNumber(text, ElementNumber(element));
                break;
            case JsonValueKind.Array:
                WriteArray(text, element.EnumerateArray(), item => WriteElement(text, item));
                break;
            case JsonValueKind.Object:
                // As JavaScript reads JSON, the last of two members with one name wins.
                var members = new Dictionary<string, JsonElement>(StringComparer.Ordinal);
                foreach (var member in element.EnumerateObject())
                {
                    members[member.Name] = member.Value;
                }

                WriteObject(text, members.Keys, key => WriteElement(text, members[key]));
                break;
            default:
                throw new ArgumentException($"{element.ValueKind} isn't a JSON value", nameof(element));
        }
    }

    /// <summary>A JSON number as a double; one too large for a double is the infinity JavaScript reads it as.</summary>
    private static double ElementNumber(JsonElement element)
    {
        if (element.TryGetDouble(out var number))
        {
            return number;
        }

        return element.GetRawText().StartsWith('-') ? double.NegativeInfinity : double.PositiveInfinity;
    }

    private static void WriteArray<T>(StringBuilder text, IEnumerable<T> items, Action<T> write)
    {
        text.Append('[');
        var first = true;
        foreach (var item in items)
        {
            if (!first)
            {
                text.Append(',');
            }

            write(item);
            first = false;
        }

        text.Append(']');
    }

    private static void WriteObject(StringBuilder text, IEnumerable<string> keys, Action<string> writeValue)
    {
        text.Append('{');
        var first = true;
        foreach (var key in keys.Order(StringComparer.Ordinal))
        {
            if (!first)
            {
                text.Append(',');
            }

            WriteString(text, key);
            text.Append(':');
            writeValue(key);
            first = false;
        }

        text.Append('}');
    }

    /// <summary>
    /// <paramref name="number"/> as ECMAScript's Number-to-String writes it, which RFC 8785 adopts: the shortest
    /// digits that read back as the number, in plain notation from 1e-6 up to 1e21 and in exponent notation outside it.
    /// </summary>
    private static void WriteNumber(StringBuilder text, double number)
    {
        if (!double.IsFinite(number))
        {
            throw new ArgumentException(Messages.Say(Messages.NumberNotFinite, ("value", NonFiniteName(number))));
        }

        if (number == 0)
        {
            text.Append('0');
            return;
        }

        if (number < 0)
        {
            text.Append('-');
        }

        var (digits, point) = ShortestDigits(Math.Abs(number));
        if (point >= digits.Length && point <= NumberNotation.MaxPlainPoint)
        {
            text.Append(digits).Append('0', point - digits.Length);
        }
        else if (point > 0 && point <= NumberNotation.MaxPlainPoint)
        {
            text.Append(digits, 0, point).Append('.').Append(digits, point, digits.Length - point);
        }
        else if (point > NumberNotation.MinPlainPoint && point <= 0)
        {
            text.Append("0.").Append('0', -point).Append(digits);
        }
        else
        {
            WriteExponent(text, digits, point - 1);
        }
    }

    private static void WriteExponent(StringBuilder text, string digits, int exponent)
    {
        text.Append(digits[0]);
        if (digits.Length > 1)
        {
            text.Append('.').Append(digits, 1, digits.Length - 1);
        }

        text.Append('e').Append(exponent < 0 ? '-' : '+').Append(Math.Abs(exponent).ToString(CultureInfo.InvariantCulture));
    }

    /// <summary>
    /// The shortest decimal digits that read back as a positive <paramref name="number"/>, without leading or trailing
    /// zeros, and where the decimal point falls among them: the number is 0.<c>digits</c> × 10^<c>point</c>.
    /// </summary>
    private static (string Digits, int Point) ShortestDigits(double number)
    {
        // "R" is the shortest round-trip form, such as 123.45, 1E-07 or 1.2345678901234568E+20.
        var written = number.ToString("R", CultureInfo.InvariantCulture);
        var exponentAt = written.IndexOf('E', StringComparison.Ordinal);
        var exponent = 0;
        var mantissa = written;
        if (exponentAt >= 0)
        {
            exponent = int.Parse(written.AsSpan(exponentAt + 1), NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture);
            mantissa = written[..exponentAt];
        }

        var pointAt = mantissa.IndexOf('.', StringComparison.Ordinal);
        var wholeDigits = pointAt < 0 ? mantissa.Length : pointAt;
        var all = mantissa.Replace(".", "", StringComparison.Ordinal);
        var significant = all.TrimStart('0');
        var leadingZeros = all.Length - significant.Length;
        return (significant.TrimEnd('0'), wholeDigits + exponent - leadingZeros);
    }

    private static string NonFiniteName(double number)
    {
        if (double.IsNaN(number))
        {
            return "NaN";
        }

        return number > 0 ? "Infinity" : "-Infinity";
    }

    /// <summary>
    /// <paramref name="value"/> quoted as <c>JSON.stringify</c> writes it: quotes, backslashes and control characters
    /// escaped, with the short escapes where JSON has them, and a lone surrogate as its <c>\u</c> escape.
    /// </summary>
    private static void WriteString(StringBuilder text, string value)
    {
        text.Append('"');
        for (var at = 0; at < value.Length; at++)
        {
            var unit = value[at];
            switch (unit)
            {
                case '"':
                    text.Append("\\\"");
                    break;
                case '\\':
                    text.Append("\\\\");
                    break;
                case '\b':
                    text.Append("\\b");
                    break;
                case '\f':
                    text.Append("\\f");
                    break;
                case '\n':
                    text.Append("\\n");
                    break;
                case '\r':
                    text.Append("\\r");
                    break;
                case '\t':
                    text.Append("\\t");
                    break;
                case < ' ':
                    WriteEscape(text, unit);
                    break;
                case var high when char.IsHighSurrogate(high) && at + 1 < value.Length && char.IsLowSurrogate(value[at + 1]):
                    text.Append(high).Append(value[++at]);
                    break;
                case var lone when char.IsSurrogate(lone):
                    WriteEscape(text, lone);
                    break;
                default:
                    text.Append(unit);
                    break;
            }
        }

        text.Append('"');
    }

    private static void WriteEscape(StringBuilder text, char unit) =>
        text.Append("\\u").Append(((int)unit).ToString("x4", CultureInfo.InvariantCulture));
}

/// <summary>Where ECMAScript's Number-to-String switches between plain and exponent notation.</summary>
internal static class NumberNotation
{
    /// <summary>The largest decimal point position written plainly: numbers below 1e21.</summary>
    internal const int MaxPlainPoint = 21;

    /// <summary>The decimal point position above which a number below 1 is written plainly: from 1e-6.</summary>
    internal const int MinPlainPoint = -6;
}
