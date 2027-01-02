using System.Text.Json;
using System.Text.RegularExpressions;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// An extension's own prefix for the IDs of the items it draws, <c>&lt;name&gt;:&lt;key&gt;</c>, so they never collide
/// with a built-in's: a lowercase name of letters and digits in hyphen-separated words, not one the built-in reserves.
/// </summary>
public sealed partial class ExtensionNamespace
{
    /// <summary>The namespace <paramref name="name"/>, which <paramref name="reserved"/> (the built-in's) must not hold.</summary>
    /// <param name="name">The namespace, such as <c>larkspur</c> or <c>my-module</c>.</param>
    /// <param name="reserved">The namespaces the built-in reserves for its own items.</param>
    /// <exception cref="ArgumentException">The name isn't a namespace, or the built-in reserves it.</exception>
    public ExtensionNamespace(string name, params IEnumerable<string> reserved)
    {
        ArgumentNullException.ThrowIfNull(name);
        ArgumentNullException.ThrowIfNull(reserved);
        if (!Pattern().IsMatch(name))
        {
            throw new ArgumentException(
                $"{Quoted(name)} isn't a namespace: it's lowercase letters and digits in hyphen-separated words, starting with a letter",
                nameof(name));
        }

        if (reserved.Contains(name, StringComparer.Ordinal))
        {
            throw new ArgumentException($"The namespace {Quoted(name)} is reserved by the built-in", nameof(name));
        }

        Name = name;
    }

    /// <summary>The namespace's name.</summary>
    public string Name { get; }

    /// <summary>The ID <c>&lt;name&gt;:&lt;key&gt;</c> of the item <paramref name="key"/> in this namespace.</summary>
    /// <param name="key">The item's key in the namespace, nonempty.</param>
    /// <exception cref="ArgumentException">The key is empty.</exception>
    public string Id(string key)
    {
        if (string.IsNullOrEmpty(key))
        {
            throw new ArgumentException($"An ID in the namespace {Name} needs a nonempty key", nameof(key));
        }

        return $"{Name}:{key}";
    }

    /// <inheritdoc/>
    public override string ToString() => Name;

    internal static string Quoted(string text) => JsonSerializer.Serialize(text);

    /// <summary>Lowercase letters and digits in hyphen-separated words, starting with a letter: a namespace, or a guarantee's extractor or name.</summary>
    [GeneratedRegex("^[a-z][a-z0-9]*(?:-[a-z0-9]+)*\\z", RegexOptions.CultureInvariant)]
    internal static partial Regex Pattern();
}
