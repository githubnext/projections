namespace GitHubNext.Projections.Extractor;

/// <summary>
/// Publishing the extractor's one document, the extraction or a failure report
/// (.decisions/0070-extractor-result-file.md): to the file the request names in <c>result</c>, written beside it and
/// renamed to it once, so nothing else the process prints can mix with it; else to stdout, as the runner reads it from
/// an extractor that doesn't publish one.
/// </summary>
internal static class Publishing
{
    /// <summary>The request's <c>result</c>, when it names a file the SDK can publish to.</summary>
    internal static ResultFile? Target(Request? request) =>
        request?.Result is { } result && Path.IsPathFullyQualified(result.File) && result.MaxBytes >= 1 ? result : null;

    /// <summary>
    /// Publishes <paramref name="document"/>, whole: to <paramref name="target"/>'s file, written to
    /// <c>&lt;file&gt;.tmp</c> (which must not exist), closed, then renamed to it; else to <paramref name="stdout"/>.
    /// </summary>
    internal static void Publish(ResultFile? target, byte[] document, Stream stdout)
    {
        if (target is null)
        {
            stdout.Write(document);
            stdout.Flush();
            return;
        }

        var temporary = target.File + ".tmp";
        var options = new FileStreamOptions { Mode = FileMode.CreateNew, Access = FileAccess.Write };
        if (!OperatingSystem.IsWindows())
        {
            options.UnixCreateMode = UnixFileMode.UserRead | UnixFileMode.UserWrite;
        }

        using (var file = new FileStream(temporary, options))
        {
            file.Write(document);
        }

        File.Move(temporary, target.File);
    }
}
