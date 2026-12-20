namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A path of the examined revision that an extractor may not read, saying why: it leaves the repository, traverses a
/// symlink, has a parent that isn't a directory, can't be accessed, or isn't one of the revision's files.
/// </summary>
public sealed class ExtractorInputException : IOException
{
    /// <summary>An input refused for no stated reason.</summary>
    public ExtractorInputException()
    {
    }

    /// <summary>An input refused, saying why.</summary>
    public ExtractorInputException(string message)
        : base(message)
    {
    }

    /// <summary>An input refused, saying why, because of <paramref name="innerException" />.</summary>
    public ExtractorInputException(string message, Exception innerException)
        : base(message, innerException)
    {
    }

    /// <summary>The input <paramref name="path" /> refused, saying why.</summary>
    public ExtractorInputException(string message, string path, Exception? innerException = null)
        : base(message, innerException)
    {
        Path = path;
    }

    /// <summary>The path refused, as the extractor gave it; <see langword="null" /> when not known.</summary>
    public string? Path { get; }
}
