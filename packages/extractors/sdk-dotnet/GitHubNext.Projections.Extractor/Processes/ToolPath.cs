namespace GitHubNext.Projections.Extractor;

/// <summary>
/// Finding a tool named without a path as the tool's own environment would, as Rust, Node, Python and Go do: on its
/// <c>PATH</c> (with its <c>PATHEXT</c> on Windows), never this process's, which <see cref="System.Diagnostics.Process"/>
/// would search.
/// </summary>
internal static class ToolPath
{
    /// <summary>What Windows tries after a name without an extension when <c>PATHEXT</c> doesn't say.</summary>
    private const string WindowsExtensions = ".COM;.EXE;.BAT;.CMD";

    /// <summary>The execute bits, any of which makes a file a program on Unix.</summary>
    private const UnixFileMode Executable = UnixFileMode.UserExecute | UnixFileMode.GroupExecute | UnixFileMode.OtherExecute;

    /// <summary>
    /// The program <paramref name="tool"/> names: <paramref name="tool"/> itself when it has a path, or when
    /// <paramref name="environment"/> has no <c>PATH</c> to search (the process finds it as it always has); else the first
    /// program of that name in a directory on that <c>PATH</c>, or <see langword="null"/> when there's none.
    /// </summary>
    internal static string? Resolved(string tool, IReadOnlyDictionary<string, string> environment)
    {
        if (tool.Contains('/', StringComparison.Ordinal) || tool.Contains(Path.DirectorySeparatorChar, StringComparison.Ordinal) || Path.IsPathRooted(tool))
        {
            return tool;
        }

        if (Variable(environment, "PATH") is not { } path)
        {
            return tool;
        }

        foreach (var directory in path.Split(Path.PathSeparator, StringSplitOptions.RemoveEmptyEntries))
        {
            foreach (var candidate in Candidates(Path.Join(directory, tool), environment))
            {
                if (IsProgram(candidate))
                {
                    return candidate;
                }
            }
        }

        return null;
    }

    /// <summary><paramref name="environment"/>'s variable <paramref name="name"/>, in any case on Windows, as Windows reads names.</summary>
    private static string? Variable(IReadOnlyDictionary<string, string> environment, string name)
    {
        var comparison = OperatingSystem.IsWindows() ? StringComparison.OrdinalIgnoreCase : StringComparison.Ordinal;
        return environment.FirstOrDefault(variable => string.Equals(variable.Key, name, comparison)).Value;
    }

    /// <summary>The files <paramref name="path"/> may name: on Windows, without an extension, it with each of <c>PATHEXT</c>'s.</summary>
    private static IEnumerable<string> Candidates(string path, IReadOnlyDictionary<string, string> environment)
    {
        if (!OperatingSystem.IsWindows() || Path.HasExtension(path))
        {
            return [path];
        }

        var extensions = Variable(environment, "PATHEXT") is { Length: > 0 } given ? given : WindowsExtensions;
        return extensions.Split(';', StringSplitOptions.RemoveEmptyEntries).Select(extension => path + extension);
    }

    /// <summary>Whether <paramref name="path"/> is a file that can run: on Unix, one with an execute bit.</summary>
    private static bool IsProgram(string path) =>
        File.Exists(path) && (OperatingSystem.IsWindows() || (File.GetUnixFileMode(path) & Executable) != 0);
}
