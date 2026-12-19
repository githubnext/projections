using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;
using System.Text.RegularExpressions;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// A fact a gatherer collected (docs/contracts/facts.md): its kind, its ID when other facts refer to it, and the
/// kind's fields. Each kind a library reads is a class deriving from this one; a kind it doesn't read is an
/// <see cref="UnknownFact"/>. Fields a kind's class doesn't know are kept in <see cref="Unknown"/>, so facts read and
/// written back are unchanged.
/// </summary>
internal abstract class Fact
{
    /// <summary>A fact of <paramref name="kind"/>.</summary>
    protected Fact(string kind) => Kind = kind;

    /// <summary>The fact's kind, namespaced by the library that reads it (<c>efcore.entity</c>).</summary>
    [JsonPropertyName("kind")]
    [JsonPropertyOrder(-2)]
    public string Kind { get; }

    /// <summary>The fact's ID, when other facts refer to it.</summary>
    [JsonPropertyName("id")]
    [JsonPropertyOrder(-1)]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Id { get; set; }

    /// <summary>Fields this release doesn't know, kept so that what is read is written back unchanged.</summary>
    [JsonExtensionData]
    public Dictionary<string, JsonElement>? Unknown { get; set; }

    /// <summary>
    /// Checks the fact against its kind's schema where its type can't: lengths, patterns and bounds. A kind's generated
    /// class overrides it; an error says which field and why.
    /// </summary>
    /// <exception cref="ArgumentException">A field breaks its kind's schema.</exception>
    protected internal virtual void Check() => CheckMinLength("id", Id, 1);

    /// <summary>
    /// <paramref name="value"/>, the item or value <paramref name="field"/> of a list or map, isn't null, which its
    /// schema doesn't allow. Reading rejects a field set to null itself, but not an item or a value set to null.
    /// </summary>
    protected static void CheckPresent(string field, object? value)
    {
        if (value is null)
        {
            throw new ArgumentException($"its {field} is null, which its schema doesn't allow");
        }
    }

    /// <summary><paramref name="value"/>, the field <paramref name="field"/>, has at least <paramref name="least"/> characters, when it is there.</summary>
    protected static void CheckMinLength(string field, string? value, int least)
    {
        if (value is not null && Characters(value) < least)
        {
            throw new ArgumentException($"its {field} must have at least {least} characters, not {Characters(value)}");
        }
    }

    /// <summary><paramref name="value"/>, the field <paramref name="field"/>, has at most <paramref name="most"/> characters, when it is there.</summary>
    protected static void CheckMaxLength(string field, string? value, int most)
    {
        if (value is not null && Characters(value) > most)
        {
            throw new ArgumentException($"its {field} must have at most {most} characters, not {Characters(value)}");
        }
    }

    /// <summary><paramref name="value"/>, the field <paramref name="field"/>, matches <paramref name="pattern"/>, when it is there.</summary>
    protected static void CheckPattern(string field, string? value, string pattern)
    {
        if (value is not null && !Regex.IsMatch(value, pattern, RegexOptions.CultureInvariant))
        {
            throw new ArgumentException($"its {field} must match {pattern}, not {JsonSerializer.Serialize(value)}");
        }
    }

    /// <summary><paramref name="value"/>, the field <paramref name="field"/>, is at least <paramref name="least"/>, when it is there.</summary>
    protected static void CheckMinimum(string field, double? value, double least)
    {
        if (value < least)
        {
            throw new ArgumentException(string.Create(CultureInfo.InvariantCulture, $"its {field} must be at least {least}, not {value}"));
        }
    }

    /// <summary><paramref name="value"/>, the field <paramref name="field"/>, is at most <paramref name="most"/>, when it is there.</summary>
    protected static void CheckMaximum(string field, double? value, double most)
    {
        if (value > most)
        {
            throw new ArgumentException(string.Create(CultureInfo.InvariantCulture, $"its {field} must be at most {most}, not {value}"));
        }
    }

    /// <summary>
    /// <paramref name="value"/>, the field <paramref name="field"/>, a JSON object, has each of <paramref name="names"/>,
    /// when it is there.
    /// </summary>
    protected static void CheckRequired(string field, JsonObject? value, params string[] names)
    {
        if (value is not null && names.FirstOrDefault(name => !value.ContainsKey(name)) is { } missing)
        {
            throw new ArgumentException($"its {field} must have {missing}");
        }
    }

    /// <summary>
    /// The JSON object <paramref name="record"/>'s field <paramref name="name"/> (<paramref name="field"/>) isn't null,
    /// when the object and the field are there.
    /// </summary>
    protected static void CheckJsonNotNull(string field, JsonObject? record, string name)
    {
        if (record is not null && record.TryGetPropertyValue(name, out var value) && value is null)
        {
            throw new ArgumentException($"its {field} is null, which its schema doesn't allow");
        }
    }

    /// <summary><paramref name="value"/>, the JSON field <paramref name="field"/>, is a string among <paramref name="values"/>, when it is there.</summary>
    protected static void CheckJsonEnum(string field, JsonNode? value, params string[] values)
    {
        if (value is not null && !(value is JsonValue text && text.TryGetValue<string>(out var said) && values.Contains(said, StringComparer.Ordinal)))
        {
            throw new ArgumentException($"its {field} must be one of {string.Join(", ", values.Select(each => JsonSerializer.Serialize(each)))}, not {value.ToJsonString()}");
        }
    }

    /// <summary>
    /// <paramref name="value"/>, the JSON field <paramref name="field"/>, is of the JSON type <paramref name="type"/>
    /// (<c>string</c>, <c>boolean</c>, <c>array</c> or <c>object</c>), when it is there.
    /// </summary>
    protected static void CheckJsonType(string field, JsonNode? value, string type)
    {
        if (value is not null && JsonTypeOf(value) != type)
        {
            throw new ArgumentException($"its {field} must be a JSON {type}, not {value.ToJsonString()}");
        }
    }

    /// <summary>The JSON type of <paramref name="value"/>, as JSON Schema names it.</summary>
    private static string JsonTypeOf(JsonNode value) => value.GetValueKind() switch
    {
        JsonValueKind.String => "string",
        JsonValueKind.True or JsonValueKind.False => "boolean",
        JsonValueKind.Array => "array",
        JsonValueKind.Object => "object",
        JsonValueKind.Number => "number",
        _ => "null",
    };

    /// <summary><paramref name="value"/>, the field <paramref name="field"/>, is one of <paramref name="values"/>, when it is there.</summary>
    protected static void CheckEnum(string field, string? value, params string[] values)
    {
        if (value is not null && !values.Contains(value, StringComparer.Ordinal))
        {
            throw new ArgumentException($"its {field} must be one of {string.Join(", ", values.Select(each => JsonSerializer.Serialize(each)))}, not {JsonSerializer.Serialize(value)}");
        }
    }

    /// <summary>How many characters JSON Schema counts in <paramref name="value"/>: Unicode code points.</summary>
    private static int Characters(string value) => value.EnumerateRunes().Count();
}

/// <summary>A fact of a kind the reader doesn't type: its kind and ID, and the whole object as it was read.</summary>
internal sealed class UnknownFact : Fact
{
    /// <summary>A fact of <paramref name="kind"/>, read as <paramref name="raw"/>.</summary>
    public UnknownFact(string kind, JsonObject raw)
        : base(kind)
    {
        Raw = raw;
        Id = raw["id"] is JsonValue id && id.TryGetValue<string>(out var text) ? text : null;
    }

    /// <summary>The fact as it was read, which is what is written back.</summary>
    [JsonIgnore]
    public JsonObject Raw { get; }
}
