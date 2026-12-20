namespace GitHubNext.Projections.Extractor;

/// <summary>Reading a file the runner gives an extractor while it may still hold it open.</summary>
internal static class SharedFile
{
    /// <summary>
    /// The bytes of <paramref name="file"/>, read while another process may hold it open for writing or deleting: the
    /// runner keeps the temporary files it hands an extractor (<c>repository.files</c>) open until the extractor exits,
    /// and on Windows a plain read of such a file fails as being used by another process.
    /// </summary>
    /// <param name="file">The file's path.</param>
    public static byte[] ReadAllBytes(string file)
    {
        using var stream = new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
        using var copy = new MemoryStream();
        stream.CopyTo(copy);
        return copy.ToArray();
    }
}
