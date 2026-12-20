namespace GitHubNext.Projections.Extractor;

/// <summary>
/// What a tool that ran and succeeded (exited with 0) wrote: its stdout in full, and the end of its stderr. A tool that
/// fails is a <see cref="ToolFailedException" />.
/// </summary>
public sealed class ToolOutput
{
    /// <summary>What a tool wrote.</summary>
    /// <param name="stdout">Its stdout, as UTF-8 text.</param>
    /// <param name="stderr">The end of its stderr.</param>
    public ToolOutput(string stdout, string stderr)
    {
        Stdout = stdout;
        Stderr = stderr;
    }

    /// <summary>Everything the tool wrote to stdout, as UTF-8 text.</summary>
    public string Stdout { get; }

    /// <summary>
    /// The end of what the tool wrote to stderr: its last <see cref="Contract.MaxStderr" /> bytes, after
    /// <c>[earlier output omitted]</c> when it wrote more and from the start of a line, so never a line's end without its
    /// start, decoded as UTF-8 with invalid bytes replaced.
    /// </summary>
    public string Stderr { get; }
}
