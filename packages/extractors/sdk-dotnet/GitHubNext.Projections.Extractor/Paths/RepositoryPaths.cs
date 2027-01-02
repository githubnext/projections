using System.Globalization;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// Paths in the examined revision: repository-relative paths that never leave the repository, files read without
/// traversing a symlink, and the file names Windows can't create. A request's <see cref="Request.RepositoryPath" />,
/// <see cref="Request.ReadBytes" /> and <see cref="Request.ReadText" /> use them for its revision.
/// </summary>
public static class RepositoryPaths
{
    /// <summary>The most a file read as text (<see cref="Request.ReadText" />) may hold: 32 MiB.</summary>
    public const int MaxReadBytes = 32 * 1024 * 1024;

    /// <summary>The characters that separate path segments: <c>/</c>, and on Windows also <c>\</c>.</summary>
    private static readonly char[] Separators = OperatingSystem.IsWindows() ? ['/', '\\'] : ['/'];

    /// <summary>The printable characters Windows doesn't allow in a file name.</summary>
    private const string ForbiddenOnWindows = "<>:\"|?*\\";

    /// <summary>The device names Windows reserves, whatever extension follows them.</summary>
    private static readonly string[] Devices = ["CON", "PRN", "AUX", "NUL"];

    /// <summary>The device names Windows reserves with a digit after them.</summary>
    private static readonly string[] NumberedDevices = ["COM", "LPT"];

    /// <summary>The digits that make <see cref="NumberedDevices" /> device names, superscripts included.</summary>
    private static readonly string[] DeviceDigits = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "¹", "²", "³"];

    /// <summary>
    /// <paramref name="relative" />, a repository-relative path, as a <c>/</c>-separated one: <c>.</c> and empty
    /// segments drop, and the repository's root is empty. <c>\</c> separates segments only on Windows; elsewhere it is a
    /// character of a file's name, as Git and the file system treat it.
    /// </summary>
    /// <exception cref="ExtractorInputException">The path is rooted, holds a NUL or has a <c>..</c> segment.</exception>
    public static string Normalize(string relative)
    {
        ArgumentNullException.ThrowIfNull(relative);
        return string.Join('/', Segments(relative));
    }

    /// <summary>
    /// <paramref name="relative" />, a path in the project <paramref name="project" /> (repository-relative, empty for the
    /// repository's root), as a repository-relative <c>/</c>-separated path, joined lexically: <c>.</c> and empty
    /// segments drop, and each <c>..</c> climbs one directory, out of the project if it must, but never out of the
    /// repository. The project itself is <paramref name="project" />; the repository's root is empty.
    /// </summary>
    /// <exception cref="ExtractorInputException">The path is rooted, holds a NUL or climbs out of the repository.</exception>
    public static string Join(string project, string relative)
    {
        ArgumentNullException.ThrowIfNull(project);
        ArgumentNullException.ThrowIfNull(relative);
        if (LeavesAtOnce(project) || LeavesAtOnce(relative))
        {
            throw OutsideRepository(relative);
        }

        var parts = new List<string>();
        foreach (var part in project.Split(Separators).Concat(relative.Split(Separators)))
        {
            switch (part)
            {
                case "" or ".":
                    break;
                case "..":
                    if (parts.Count == 0)
                    {
                        throw OutsideRepository(relative);
                    }

                    parts.RemoveAt(parts.Count - 1);
                    break;
                default:
                    parts.Add(part);
                    break;
            }
        }

        return string.Join('/', parts);
    }

    /// <summary>
    /// Refuses <paramref name="declared" />, a path as a definition declares it (an input, a subject anchor or a scope),
    /// when it holds a <c>\</c>, saying to use <c>/</c>. A declared path has <c>/</c> as its only separator on every
    /// system, so a <c>\</c> is refused rather than read as a separator on Windows and a file-name character elsewhere.
    /// Only declared paths are held to it: a file the revision lists may hold a <c>\</c> in its name where the system
    /// allows one.
    /// </summary>
    /// <exception cref="ExtractorInputException">The path holds a <c>\</c>.</exception>
    public static void CheckDeclared(string declared)
    {
        ArgumentNullException.ThrowIfNull(declared);
        if (declared.Contains('\\', StringComparison.Ordinal))
        {
            throw new ExtractorInputException(Messages.Say(Messages.PathBackslash, ("path", declared)), declared);
        }
    }

    /// <summary>
    /// <paramref name="path" />, a <c>/</c>-separated path or glob in the project, with its <c>.</c> and empty steps
    /// dropped and each <c>..</c> resolved against the step before it, by their text alone; the <c>..</c> steps that
    /// climb out of the project stay at its start.
    /// </summary>
    internal static string Lexical(string path)
    {
        var steps = new List<string>();
        foreach (var step in path.Split('/'))
        {
            switch (step)
            {
                case "" or ".":
                    break;
                case ".." when steps.Count > 0 && steps[^1] != "..":
                    steps.RemoveAt(steps.Count - 1);
                    break;
                default:
                    steps.Add(step);
                    break;
            }
        }

        return string.Join('/', steps);
    }

    /// <summary>
    /// The file or directory <paramref name="relative" /> (repository-relative) names under <paramref name="root" />,
    /// checked segment by segment: every parent is a directory, none is a symlink, and the path itself exists and isn't
    /// a symlink, unless <paramref name="allowFinalSymlink" /> or <paramref name="allowMissing" /> allow it.
    /// </summary>
    /// <param name="root">The repository's root directory.</param>
    /// <param name="relative">The repository-relative path.</param>
    /// <param name="allowFinalSymlink">Whether the path itself may be a symlink (never one of its parents).</param>
    /// <param name="allowMissing">Whether the path (or a parent of it) may not exist.</param>
    /// <returns>The path under <paramref name="root" />, with <c>.</c> segments dropped.</returns>
    /// <exception cref="ExtractorInputException">The path is refused, saying why.</exception>
    public static string Resolve(string root, string relative, bool allowFinalSymlink = false, bool allowMissing = false)
    {
        ArgumentNullException.ThrowIfNull(root);
        ArgumentNullException.ThrowIfNull(relative);
        var segments = Segments(relative);
        var cursor = root;
        for (var index = 0; index < segments.Count; index++)
        {
            cursor = Path.Join(cursor, segments[index]);
            var last = index + 1 == segments.Count;
            if (Entry(cursor, relative, allowMissing) is not { } entry)
            {
                continue;
            }

            if (entry.IsSymlink && !(allowFinalSymlink && last))
            {
                throw new ExtractorInputException($"Extractor input may not traverse symlinks: {relative}", relative);
            }

            if (!last && !entry.IsDirectory)
            {
                throw new ExtractorInputException($"Extractor input parent must be a directory: {relative}", relative);
            }
        }

        return cursor;
    }

    /// <summary>
    /// The size of <paramref name="path" /> when it is a regular file, never through a symlink at <paramref name="path" />
    /// itself; <see langword="null" /> for anything else, or one that can't be opened, a path holding a NUL among them. It
    /// is opened without waiting, so a named pipe in its place is refused rather than left waiting for a writer, as a
    /// tool's output file can be.
    /// </summary>
    public static long? RegularFileLength(string path)
    {
        ArgumentNullException.ThrowIfNull(path);
        // The operating system reads a path up to its first NUL: `results.json\0/missing` would be `results.json`.
        if (path.Contains('\0', StringComparison.Ordinal))
        {
            return null;
        }

        try
        {
            using var handle = NoFollow.OpenRead(path);
            return RandomAccess.GetLength(handle);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or NotSupportedException)
        {
            return null;
        }
    }

    /// <summary>
    /// The bytes of the regular file at <paramref name="path" />, at most <paramref name="maxBytes" />; never through a
    /// symlink at <paramref name="path" /> itself, even one swapped in after it was checked. <see cref="Resolve" /> checks
    /// its parents; <see cref="Request.ReadBytes" /> also opens them without following a symlink.
    /// </summary>
    /// <exception cref="IOException">The file can't be opened, isn't a regular file, or holds more than <paramref name="maxBytes" />.</exception>
    public static byte[] ReadFile(string path, int maxBytes) => ReadFile(path, maxBytes, () => OpenRead(path));

    /// <summary>
    /// The bytes of the regular file <paramref name="relative" /> under <paramref name="root" />, at most
    /// <paramref name="maxBytes" />, never through a symlink at any component below <paramref name="root" />, even one
    /// swapped in after the path was checked.
    /// </summary>
    internal static byte[] ReadFileBeneath(string root, string relative, int maxBytes) =>
        ReadFile(Path.Join([root, .. relative.Split('/')]), maxBytes, () => NoFollow.OpenBeneath(root, relative));

    private static byte[] ReadFile(string path, int maxBytes, Func<SafeFileHandle> open)
    {
        ArgumentNullException.ThrowIfNull(path);
        ArgumentOutOfRangeException.ThrowIfNegative(maxBytes);
        EntryKind? entry;
        try
        {
            entry = Inspect(path);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            throw new IOException($"Cannot open {path}", error);
        }

        if (entry is null)
        {
            throw new IOException($"Cannot open {path}", new FileNotFoundException(null, path));
        }

        if (entry.Value.IsSymlink || entry.Value.IsDirectory)
        {
            throw new IOException($"Not a regular file: {path}");
        }

        using var file = open();
        var length = RandomAccess.GetLength(file);
        if (length > maxBytes)
        {
            throw new IOException($"{path} exceeds {maxBytes} bytes");
        }

        // Read to the end, a byte past the bound at most: the file may grow while it is read.
        using var bytes = new MemoryStream((int)length);
        var chunk = new byte[Limits.ReadChunkBytes];
        while (true)
        {
            var count = RandomAccess.Read(file, chunk, bytes.Length);
            if (count == 0)
            {
                return bytes.ToArray();
            }

            bytes.Write(chunk, 0, count);
            if (bytes.Length > maxBytes)
            {
                throw new IOException($"{path} exceeded {maxBytes} bytes while reading");
            }
        }
    }

    /// <summary>
    /// Why Windows can't create <paramref name="fileName" /> (a <c>/</c>-separated path), or <see langword="null" />
    /// when it can: a character it doesn't allow in file names (<c>:</c> would write an NTFS alternate data stream,
    /// <c>\</c> another directory), a trailing dot or space it would drop, or a reserved device name. It answers the
    /// same on every platform, so it is tested everywhere.
    /// </summary>
    public static string? WindowsReason(string fileName)
    {
        ArgumentNullException.ThrowIfNull(fileName);
        foreach (var segment in fileName.Split('/'))
        {
            foreach (var character in segment)
            {
                if (character < ' ' || ForbiddenOnWindows.Contains(character, StringComparison.Ordinal))
                {
                    return $"Windows doesn't allow {Quoted(character)} in file names";
                }
            }

            if (segment.EndsWith('.') || segment.EndsWith(' '))
            {
                return "Windows drops a trailing dot or space from file names";
            }

            var stem = segment.Split('.')[0].TrimEnd(' ');
            if (IsDeviceName(stem))
            {
                return $"{stem} is a reserved device name on Windows";
            }
        }

        return null;
    }

    /// <summary>What <see cref="Entry" /> learns of a path: whether it is a symlink, and whether a directory.</summary>
    private readonly record struct EntryKind(bool IsSymlink, bool IsDirectory);

    /// <summary>The segments of the repository-relative <paramref name="relative" />, refusing one that leaves it.</summary>
    private static List<string> Segments(string relative)
    {
        var segments = relative.Split(Separators).Where(segment => segment is not ("" or ".")).ToList();
        if (LeavesAtOnce(relative) || segments.Contains(".."))
        {
            throw OutsideRepository(relative);
        }

        return segments;
    }

    /// <summary>
    /// Whether <paramref name="path" /> holds a NUL or starts at a root, or on Windows holds a <c>:</c> in any segment: a
    /// drive (<c>src/D:cache</c>), or an alternate data stream.
    /// </summary>
    private static bool LeavesAtOnce(string path) =>
        path.Contains('\0', StringComparison.Ordinal)
        || (path.Length > 0 && Separators.Contains(path[0]))
        || (OperatingSystem.IsWindows() && path.Contains(':', StringComparison.Ordinal));

    private static ExtractorInputException OutsideRepository(string relative) =>
        new($"Path must stay within the repository: {relative}", relative);

    /// <summary>
    /// What is at <paramref name="path" />, not following a symlink, or <see langword="null" /> when nothing is and
    /// <paramref name="allowMissing" /> allows that.
    /// </summary>
    private static EntryKind? Entry(string path, string relative, bool allowMissing)
    {
        EntryKind? entry;
        try
        {
            entry = Inspect(path);
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            throw new ExtractorInputException($"Cannot access extractor input {relative}", relative, error);
        }

        if (entry is null && !allowMissing)
        {
            throw new ExtractorInputException(
                $"Cannot access extractor input {relative}", relative, new FileNotFoundException(null, path));
        }

        return entry;
    }

    /// <summary>What is at <paramref name="path" />, not following a symlink, or <see langword="null" /> when nothing is.</summary>
    private static EntryKind? Inspect(string path)
    {
        try
        {
            var attributes = File.GetAttributes(path);
            var symlink = attributes.HasFlag(FileAttributes.ReparsePoint) && IsSymlink(path);
            return new EntryKind(symlink, !symlink && attributes.HasFlag(FileAttributes.Directory));
        }
        catch (Exception error) when (error is FileNotFoundException or DirectoryNotFoundException)
        {
            // A dangling symlink has no target to describe, but is a symlink all the same.
            return IsSymlink(path) ? new EntryKind(IsSymlink: true, IsDirectory: false) : null;
        }
    }

    /// <summary>Whether <paramref name="path" /> is a symlink (on Windows, a junction too).</summary>
    private static bool IsSymlink(string path)
    {
        try
        {
            return new FileInfo(path).LinkTarget is not null;
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    /// <summary>
    /// <paramref name="path" /> opened to read without following a symlink at it, and checked to be a regular file once
    /// open: one swapped for a symlink after <see cref="Inspect" /> looked at it is refused, not read through.
    /// </summary>
    private static SafeFileHandle OpenRead(string path)
    {
        try
        {
            return NoFollow.OpenRead(path);
        }
        catch (UnauthorizedAccessException error)
        {
            throw new IOException($"Cannot open {path}", error);
        }
    }

    /// <summary>Whether <paramref name="stem" />, a file name without its extensions, is a device name Windows reserves.</summary>
    private static bool IsDeviceName(string stem)
    {
        var named = stem.Length >= 3 && Ascii.IsValid(stem.AsSpan(0, 3));
        if (!named)
        {
            return false;
        }

        if (Devices.Any(device => stem.Equals(device, StringComparison.OrdinalIgnoreCase)))
        {
            return true;
        }

        return NumberedDevices.Any(prefix => stem.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
            && DeviceDigits.Contains(stem[3..]);
    }

    /// <summary><paramref name="character" /> quoted as Rust's <c>{:?}</c> writes a character, as every SDK says it.</summary>
    private static string Quoted(char character) => character switch
    {
        '\t' => @"'\t'",
        '\r' => @"'\r'",
        '\n' => @"'\n'",
        '\0' => @"'\0'",
        '\\' => @"'\\'",
        < ' ' => string.Create(CultureInfo.InvariantCulture, $"'\\u{{{(int)character:x}}}'"),
        _ => $"'{character}'",
    };

    /// <summary>The sizes reading a file uses.</summary>
    private static class Limits
    {
        /// <summary>How much of a file one read takes.</summary>
        internal const int ReadChunkBytes = 64 * 1024;
    }
}
