namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// Native paths compared by their components, as Rust compares them: repeated separators and <c>.</c> segments don't
/// count, and <c>\</c> separates only on Windows.
/// </summary>
internal static class NativePaths
{
    /// <summary>The characters that separate path segments: <c>/</c>, and on Windows also <c>\</c>.</summary>
    private static readonly char[] Separators = OperatingSystem.IsWindows() ? ['/', '\\'] : ['/'];

    /// <summary>
    /// The components of <paramref name="path" />: a Windows drive (<c>C:</c>) and the root (<c>/</c>) when it has them,
    /// then its names.
    /// </summary>
    internal static List<string> Components(string path)
    {
        var components = new List<string>();
        var rest = path;
        if (OperatingSystem.IsWindows() && rest.Length >= 2 && char.IsAsciiLetter(rest[0]) && rest[1] == ':')
        {
            components.Add($"{char.ToUpperInvariant(rest[0])}:");
            rest = rest[2..];
        }

        if (rest.Length > 0 && Separators.Contains(rest[0]))
        {
            components.Add("/");
        }

        components.AddRange(rest.Split(Separators).Where(name => name is not ("" or ".")));
        return components;
    }

    /// <summary>Whether <paramref name="path" /> is <paramref name="prefix" /> or inside it.</summary>
    internal static bool StartsWith(string path, string prefix) => Within(Components(path), Components(prefix)) is not null;

    /// <summary>Whether <paramref name="one" /> and <paramref name="other" /> name the same path.</summary>
    internal static bool Same(string one, string other) => Components(one).SequenceEqual(Components(other), StringComparer.Ordinal);

    /// <summary>
    /// What follows <paramref name="prefix" /> in <paramref name="components" />, when they start with it;
    /// <see langword="null" /> otherwise.
    /// </summary>
    internal static List<string>? Within(List<string> components, List<string> prefix)
    {
        if (prefix.Count > components.Count || !components.Take(prefix.Count).SequenceEqual(prefix, StringComparer.Ordinal))
        {
            return null;
        }

        return components[prefix.Count..];
    }

    /// <summary><paramref name="path" /> with its separators as <c>/</c>: on Windows <c>\</c> becomes <c>/</c>; elsewhere it is a character of a name.</summary>
    internal static string Slashed(string path) => OperatingSystem.IsWindows() ? path.Replace('\\', '/') : path;
}
