using System.Collections.Concurrent;
using System.Globalization;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

/// <summary>What a piece of one table costs: its lengths' costs in thousandths of a token, and each character past them.</summary>
internal sealed record TokenCosts(long[] Lengths, long Beyond);

/// <summary>A measured range, per mille of the estimate.</summary>
internal readonly record struct TokenRange(long Low, long High);

/// <summary>A range of code points and the class of the characters in it.</summary>
internal readonly record struct ClassRange(int First, int Last, CharClass Class);

/// <summary>One family's column of a weight table: its measured range, or the families it spans, and its costs.</summary>
internal sealed record TokenFamily(string Name, TokenRange? Range, IReadOnlyList<string>? Spans, TokenCosts[] Costs);

/// <summary>A version's weight table (packages/tokens/weights/&lt;version&gt;.json), read for estimating.</summary>
internal sealed class TokenEstimator
{
    private static readonly ConcurrentDictionary<string, TokenEstimator> Read = new(StringComparer.Ordinal);

    private static readonly Dictionary<string, string> Tables =
        TokenWeights.Tables.ToDictionary(table => table.Version, table => table.Table, StringComparer.Ordinal);

    private static readonly JsonSerializerOptions Quoting = new() { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    private TokenEstimator(string version, JsonObject table)
    {
        Version = version;
        Scripts = [.. Strings(table["scripts"])];
        Other = TokenClasses.OfScript(Scripts.IndexOf("other"));
        Ranges = [.. Array(table["classes"]).Select(ClassRangeOf)];
        Common = new HashSet<string>(
            Text(table["common"]).Split(' ', StringSplitOptions.RemoveEmptyEntries),
            StringComparer.Ordinal);
        DefaultFamily = Text(table["default"]);
        string[] tableNames = [.. TokenClasses.FixedTables, .. Scripts];
        Families = (table["families"] as JsonObject ?? []).ToDictionary(
            family => family.Key,
            family => FamilyOf(family.Key, family.Value as JsonObject ?? [], tableNames),
            StringComparer.Ordinal);
    }

    /// <summary>The token estimator versions this SDK ships, oldest first.</summary>
    internal static IReadOnlyList<string> Versions { get; } = [.. TokenWeights.Tables.Select(table => table.Version)];

    internal string Version { get; }

    internal List<string> Scripts { get; }

    /// <summary>The class of a character no range holds: the <c>other</c> script's.</summary>
    internal CharClass Other { get; }

    /// <summary>The classes of code points past ASCII, by range, in order.</summary>
    internal List<ClassRange> Ranges { get; }

    /// <summary>The words that cost one token whatever their shape.</summary>
    internal HashSet<string> Common { get; }

    internal string DefaultFamily { get; }

    internal Dictionary<string, TokenFamily> Families { get; }

    /// <summary>A version's weight table, read the first time it is used.</summary>
    internal static TokenEstimator Of(string version)
    {
        if (Read.TryGetValue(version, out var known))
        {
            return known;
        }

        if (!Tables.TryGetValue(version, out var json))
        {
            throw new ArgumentException(
                $"unknown token estimator {Quote(version)}; expected one of {string.Join(", ", Versions)}");
        }

        return Read.GetOrAdd(version, new TokenEstimator(version, JsonNode.Parse(json)?.AsObject() ?? []));
    }

    /// <summary>A family's column, by name or the version's default.</summary>
    internal TokenFamily Family(string? name)
    {
        var chosen = name ?? DefaultFamily;
        if (Families.TryGetValue(chosen, out var column))
        {
            return column;
        }

        var known = string.Join(", ", Families.Keys.Order(StringComparer.Ordinal));
        throw new ArgumentException(
            $"unknown token family {Quote(chosen)} in estimator {Version}; expected one of {known}");
    }

    /// <summary>A string as JSON writes it, as the other SDKs quote names in their messages.</summary>
    internal static string Quote(string value) => JsonSerializer.Serialize(value, Quoting);

    private TokenFamily FamilyOf(string name, JsonObject column, string[] tableNames)
    {
        var tables = column["tables"] as JsonObject ?? [];
        var costs = tableNames.Select(table => tables[table] is JsonObject entry
            ? new TokenCosts([.. Array(entry["lengths"]).Select(Number)], Number(entry["beyond"]))
            : throw new InvalidDataException($"token estimator {Version}: {name} has no {table} table"));
        TokenRange? range = column["range"] is JsonObject r ? new TokenRange(Number(r["low"]), Number(r["high"])) : null;
        var spans = column["spans"] is JsonArray s ? Strings(s).ToList() : null;
        return new TokenFamily(name, range, spans, [.. costs]);
    }

    private ClassRange ClassRangeOf(JsonNode? entry)
    {
        var parts = Strings(entry).ToList();
        var name = parts[2];
        var c = TokenClasses.Named.TryGetValue(name, out var named) ? named : TokenClasses.OfScript(Scripts.IndexOf(name));
        return new ClassRange(Hex(parts[0]), Hex(parts[1]), c);
    }

    private static int Hex(string text) => int.Parse(text, NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture);

    private static JsonArray Array(JsonNode? node) => node as JsonArray ?? [];

    private static IEnumerable<string> Strings(JsonNode? node) => Array(node).Select(Text);

    private static string Text(JsonNode? node) => node?.GetValue<string>() ?? "";

    private static long Number(JsonNode? node) => node?.GetValue<long>() ?? 0;
}
