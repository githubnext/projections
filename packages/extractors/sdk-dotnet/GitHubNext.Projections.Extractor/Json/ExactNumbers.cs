using System.Globalization;
using System.Numerics;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// The writer for numbers past JavaScript's safe-integer range and the objects that look like the form it writes them
/// in ("Exact numbers" and "Reserved forms" in the extractions contract), and the reader that reads them back.
/// </summary>
internal static partial class ExactNumbers
{
    /// <summary>The reserved name of an exact number.</summary>
    private const string ExactNumber = "exactNumber";

    /// <summary>The largest integer JavaScript holds exactly, <c>Number.MAX_SAFE_INTEGER</c>.</summary>
    private static readonly BigInteger SafeInteger = (BigInteger.One << 53) - 1;

    [GeneratedRegex("^-?[0-9]+$")]
    private static partial Regex IntegerText();

    /// <summary>An integer's text as an exact number writes it.</summary>
    [GeneratedRegex("^-?(0|[1-9][0-9]*)$")]
    private static partial Regex CanonicalInteger();

    /// <summary>A double's text as an exact number writes it.</summary>
    [GeneratedRegex(@"^-?[1-9](\.[0-9]*[1-9])?e[+-](0|[1-9][0-9]*)$")]
    private static partial Regex ExponentText();

    /// <summary>
    /// Writes <paramref name="extraction"/>'s free-form data as the Engine holds it: in its items' data and its
    /// metadata, each one-key object whose key is <c>exactNumber</c> after any <c>~</c> escaped with one more
    /// <c>~</c>, whatever its value, then each number past JavaScript's safe-integer range (a <c>long</c>,
    /// <c>ulong</c>, <c>Int128</c>, <c>BigInteger</c>, an integer-valued <c>double</c>, or a JSON number by its text) as
    /// an exact number, <c>{"exactNumber": "&lt;text&gt;"}</c>, declaring <c>exactNumber</c> in its
    /// <c>reservedForms</c> when it escaped or wrote any. One that declares it already is escaped already, so only its
    /// numbers are written. Each item's data and the metadata are replaced, never changed in place.
    /// </summary>
    public static void Write(Extraction extraction)
    {
        var writer = new Writer(!(extraction.ReservedForms?.Contains(ExactNumber) ?? false));
        foreach (var entity in extraction.Entities)
        {
            entity.Data = writer.Fields(entity.Data);
        }

        foreach (var relationship in extraction.Relationships)
        {
            relationship.Data = writer.Fields(relationship.Data);
        }

        extraction.Metadata = writer.Fields(extraction.Metadata);
        if (writer.Declared && writer.Escaping)
        {
            extraction.ReservedForms = [.. extraction.ReservedForms ?? [], ExactNumber];
        }
    }

    /// <summary>
    /// <paramref name="value"/> as an extractor holds it, read back from what a writer wrote (a generated value the
    /// generation store replays, or the inputs of a definition that declares its reserved forms): each exact number as
    /// a JSON number of its text, which <see cref="Write"/> writes back as it was, and each escaped key with one
    /// <c>~</c> less.
    /// </summary>
    public static JsonNode? Decoded(JsonNode? value) => value switch
    {
        JsonArray items => new JsonArray([.. items.Select(Decoded)]),
        JsonObject fields when Exact(fields) is { } text && (CanonicalInteger().IsMatch(text) || ExponentText().IsMatch(text)) => JsonNode.Parse(text),
        JsonObject fields => Plain(fields),
        _ => value?.DeepClone(),
    };

    /// <summary>Whether a definition's <c>reservedForms</c> declares <c>exactNumber</c>.</summary>
    public static bool Declares(JsonObject definition) =>
        definition["reservedForms"] is JsonArray names && names.Any(name => name?.GetValueKind() == JsonValueKind.String && name.GetValue<string>() == ExactNumber);

    private static JsonObject Plain(JsonObject fields)
    {
        var plain = new JsonObject();
        foreach (var (key, item) in fields)
        {
            var written = fields.Count == 1 && key.StartsWith('~') && Collides(key) ? key[1..] : key;
            plain[written] = Decoded(item);
        }

        return plain;
    }

    /// <summary>The text an exact number holds, or null for any other object.</summary>
    private static string? Exact(JsonObject fields) =>
        fields.Count == 1 && fields[ExactNumber] is JsonValue text && text.GetValueKind() == JsonValueKind.String ? text.GetValue<string>() : null;

    private static bool Collides(string key) => key.TrimStart('~') == ExactNumber;

    /// <summary>The canonical text of an integer past the safe range, or null for one within it.</summary>
    private static string? Integer(BigInteger integer) =>
        BigInteger.Abs(integer) > SafeInteger ? integer.ToString(CultureInfo.InvariantCulture) : null;

    /// <summary>
    /// The canonical text of an integer-valued double past the safe range, in exponent form as ECMAScript's
    /// <c>toExponential()</c> writes it (<c>1e+308</c>, <c>9.223372036854776e+18</c>), or null for any other double.
    /// </summary>
    private static string? Double(double number)
    {
        if (!double.IsFinite(number) || Math.Truncate(number) != number || Math.Abs(number) <= (double)SafeInteger)
        {
            return null;
        }

        // The shortest round-trip digits, as "R" gives them, laid out with one before the point and a signed exponent.
        var shortest = number.ToString("R", CultureInfo.InvariantCulture);
        var negative = shortest.StartsWith('-');
        var (mantissa, exponent) = shortest.TrimStart('-').Split('E') is [var digits, var power]
            ? (digits, int.Parse(power, CultureInfo.InvariantCulture))
            : (shortest.TrimStart('-'), 0);
        var point = mantissa.IndexOf('.');
        var whole = point < 0 ? mantissa : mantissa[..point];
        var places = (whole + (point < 0 ? string.Empty : mantissa[(point + 1)..])).TrimStart('0');
        var power10 = exponent + whole.TrimStart('0').Length - 1;
        places = places.TrimEnd('0');
        var written = places.Length > 1 ? $"{places[0]}.{places[1..]}" : places;
        return $"{(negative ? "-" : string.Empty)}{written}e{(power10 >= 0 ? "+" : "-")}{Math.Abs(power10)}";
    }

    /// <summary>
    /// The canonical text of a JSON number past the safe range, read by its grammar, or null. A double's text in exponent
    /// form past the range, as a reader decodes an exact number to, is kept as it is, even one no <c>double</c> holds
    /// (<c>1e+400</c>) or writes (more digits than a double has).
    /// </summary>
    private static string? Text(string text)
    {
        if (IntegerText().IsMatch(text))
        {
            return Integer(BigInteger.Parse(text, CultureInfo.InvariantCulture));
        }

        var number = double.Parse(text, CultureInfo.InvariantCulture);
        return ExponentText().IsMatch(text) && (!double.IsFinite(number) || Double(number) is not null) ? text : Double(number);
    }

    /// <summary>The canonical text of a number past the safe range a value holds, or null.</summary>
    private static string? Number(JsonValue value)
    {
        if (value.TryGetValue(out JsonElement element))
        {
            return element.ValueKind == JsonValueKind.Number ? Text(element.GetRawText()) : null;
        }

        if (value.TryGetValue(out BigInteger big))
        {
            return Integer(big);
        }

        if (value.TryGetValue(out Int128 wide))
        {
            return Integer((BigInteger)wide);
        }

        if (value.TryGetValue(out UInt128 unsignedWide))
        {
            return Integer((BigInteger)unsignedWide);
        }

        if (value.TryGetValue(out long integer))
        {
            return Integer(integer);
        }

        if (value.TryGetValue(out ulong unsigned))
        {
            return Integer(unsigned);
        }

        if (value.TryGetValue(out decimal exact))
        {
            // A fractional one is read as the double it is nearest, as the Engine reads its JSON.
            return decimal.Truncate(exact) == exact ? Integer(new BigInteger(exact)) : Double((double)exact);
        }

        if (value.TryGetValue(out double number))
        {
            return Double(number);
        }

        return value.TryGetValue(out float single) ? Double(single) : null;
    }

    /// <summary>How one extraction is written: whether it escapes, and whether it escaped or wrote any.</summary>
    private sealed class Writer(bool escaping)
    {
        public bool Escaping { get; } = escaping;

        public bool Declared { get; private set; }

        /// <summary>Each value of <paramref name="fields"/>, never the object itself: data and metadata aren't forms.</summary>
        public JsonObject? Fields(JsonObject? fields)
        {
            if (fields is null)
            {
                return null;
            }

            var written = new JsonObject();
            foreach (var (key, item) in fields)
            {
                written[key] = Value(item);
            }

            return written;
        }

        private JsonNode? Value(JsonNode? value)
        {
            switch (value)
            {
                case JsonArray items:
                    return new JsonArray([.. items.Select(Value)]);
                case JsonObject fields when Escaping && fields.Count == 1 && Collides(fields.First().Key):
                    Declared = true;
                    var (key, inner) = fields.First();
                    return new JsonObject { [$"~{key}"] = Value(inner) };
                case JsonObject fields:
                    return Fields(fields);
                case JsonValue number when Number(number) is { } text:
                    Declared = true;
                    return new JsonObject { [ExactNumber] = text };
                case JsonValue other when other.TryGetValue(out BigInteger big):
                    return JsonValue.Create((long)big);
                default:
                    return value?.DeepClone();
            }
        }
    }
}
