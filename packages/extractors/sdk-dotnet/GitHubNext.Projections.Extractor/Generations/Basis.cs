using System.Buffers;
using System.Collections.ObjectModel;
using System.Globalization;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// What a generated value was generated from (docs/design/generated-values.md): named parts, each a nonempty string
/// of at most <see cref="Contract.MaxBasisPartBytes"/> bytes. Store a basis in the item's data beside the value, and
/// declare it with a <see cref="Volatile"/> whose <c>Generated</c> is true and whose <c>Basis</c> points at it.
/// </summary>
public static class Basis
{
    private const string Model = "model";

    private static readonly SearchValues<char> PartNameCharacters =
        SearchValues.Create("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-");

    /// <summary>
    /// A basis from text parts: each hashed as its UTF-8 bytes (<c>sha256:</c> and the lowercase hex digest), except
    /// those named in <paramref name="verbatim"/> (by default <c>model</c>), kept as written so a change can say which
    /// model replaced which. Put in the source the model read, the prompt and, when a model change should count, the
    /// pinned model ID; never seeds, timestamps or credentials.
    /// </summary>
    /// <param name="parts">The parts, 1 to <see cref="Contract.MaxBasisParts"/>, each named by a letter, then up to 63
    /// letters, digits, <c>_</c> or <c>-</c>.</param>
    /// <param name="verbatim">The parts kept as written, each a nonempty string of at most
    /// <see cref="Contract.MaxBasisPartBytes"/> UTF-8 bytes: by default <c>model</c>, and none when empty.</param>
    /// <returns>The basis, its parts in the order given.</returns>
    /// <exception cref="ArgumentException">There are too few or too many parts, a name isn't a part name, or a
    /// verbatim part isn't a short enough nonempty string.</exception>
    public static IReadOnlyDictionary<string, string> Of(IReadOnlyDictionary<string, string> parts, IEnumerable<string>? verbatim = null)
    {
        ArgumentNullException.ThrowIfNull(parts);
        return Make([.. parts.Select(part => KeyValuePair.Create(part.Key, (JsonNode?)JsonValue.Create(part.Value)))], verbatim);
    }

    /// <summary>
    /// A basis from parts that may be any JSON: each hashed, text as its UTF-8 bytes and anything else as its
    /// <see cref="CanonicalJson"/>, except those named in <paramref name="verbatim"/> (by default <c>model</c>), kept
    /// as written so a change can say which model replaced which. Put in the source the model read, the prompt (with
    /// its examples and parameters) and, when a model change should count, the pinned model ID; never seeds,
    /// timestamps or credentials.
    /// </summary>
    /// <param name="parts">The parts, 1 to <see cref="Contract.MaxBasisParts"/>, each named by a letter, then up to 63
    /// letters, digits, <c>_</c> or <c>-</c>.</param>
    /// <param name="verbatim">The parts kept as written, each a nonempty string of at most
    /// <see cref="Contract.MaxBasisPartBytes"/> UTF-8 bytes: by default <c>model</c>, and none when empty.</param>
    /// <returns>The basis, its parts in the order given.</returns>
    /// <exception cref="ArgumentException">There are too few or too many parts, a name isn't a part name, a verbatim
    /// part isn't a short enough nonempty string, or a part holds a number that isn't finite.</exception>
    public static IReadOnlyDictionary<string, string> Of(IReadOnlyDictionary<string, JsonNode?> parts, IEnumerable<string>? verbatim = null)
    {
        ArgumentNullException.ThrowIfNull(parts);
        return Make([.. parts], verbatim);
    }

    /// <summary>
    /// A basis's digest: <c>sha256:</c> over its canonical JSON. With a generated declaration's path, the key the
    /// generation store keeps a value under.
    /// </summary>
    public static string Digest(IReadOnlyDictionary<string, string> basis)
    {
        ArgumentNullException.ThrowIfNull(basis);
        var parts = new JsonObject();
        foreach (var (name, value) in basis)
        {
            parts[name] = value;
        }

        return Sha256(CanonicalJson.Write(parts));
    }

    /// <summary><c>sha256:</c> and the lowercase hex SHA-256 of <paramref name="text"/>'s UTF-8 bytes.</summary>
    internal static string Sha256(string text) =>
        "sha256:" + Convert.ToHexStringLower(SHA256.HashData(Encoding.UTF8.GetBytes(text)));

    private static ReadOnlyDictionary<string, string> Make(List<KeyValuePair<string, JsonNode?>> parts, IEnumerable<string>? verbatim)
    {
        if (parts.Count is 0 or > Contract.MaxBasisParts)
        {
            throw new ArgumentException(Messages.Say(
                Messages.BasisPartCount,
                ("maxBasisParts", Contract.MaxBasisParts.ToString(CultureInfo.InvariantCulture)),
                ("count", parts.Count.ToString(CultureInfo.InvariantCulture))));
        }

        var kept = new HashSet<string>(verbatim ?? [Model], StringComparer.Ordinal);
        var basis = new OrderedDictionary<string, string>(StringComparer.Ordinal);
        foreach (var (name, value) in parts)
        {
            if (!IsPartName(name))
            {
                throw new ArgumentException(Messages.Say(Messages.BasisPartName, ("name", CanonicalJson.Quote(name))));
            }

            basis[name] = kept.Contains(name) ? Verbatim(name, value) : Hashed(value);
        }

        return new ReadOnlyDictionary<string, string>(basis);
    }

    private static bool IsPartName(string name) =>
        name.Length is > 0 and <= BasisLimits.MaxPartNameLength
        && char.IsAsciiLetter(name[0])
        && !name.AsSpan(1).ContainsAnyExcept(PartNameCharacters);

    private static string Verbatim(string name, JsonNode? value)
    {
        if (value is JsonValue text && text.TryGetValue<string>(out var written)
            && written.Length > 0 && Encoding.UTF8.GetByteCount(written) <= Contract.MaxBasisPartBytes)
        {
            return written;
        }

        throw new ArgumentException(Messages.Say(
            Messages.BasisVerbatimPart,
            ("name", name),
            ("maxBasisPartBytes", Contract.MaxBasisPartBytes.ToString(CultureInfo.InvariantCulture))));
    }

    private static string Hashed(JsonNode? value)
    {
        if (value is JsonValue text && text.TryGetValue<string>(out var written))
        {
            return Sha256(written);
        }

        return Sha256(CanonicalJson.Write(value));
    }
}

/// <summary>The limits of a basis that its shared messages state rather than the contract's constants.</summary>
internal static class BasisLimits
{
    /// <summary>A part name's longest length: a letter, then up to 63 letters, digits, <c>_</c> or <c>-</c>.</summary>
    internal const int MaxPartNameLength = 64;
}
