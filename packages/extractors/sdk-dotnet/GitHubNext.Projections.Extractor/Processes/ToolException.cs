using System.Globalization;
using System.Text;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A tool that couldn't run to a usable result: it didn't start (<see cref="ToolNotStartedException" />), failed
/// (<see cref="ToolFailedException" />), wrote more than the extraction may read
/// (<see cref="ToolOutputTooLargeException" />), or wrote stdout that isn't UTF-8.
/// </summary>
public class ToolException : Exception
{
    /// <summary>A tool that couldn't run, for no stated reason.</summary>
    public ToolException()
    {
    }

    /// <summary>A tool that couldn't run, saying why.</summary>
    public ToolException(string message)
        : base(message)
    {
    }

    /// <summary>A tool that couldn't run, saying why, because of <paramref name="innerException" />.</summary>
    public ToolException(string message, Exception innerException)
        : base(message, innerException)
    {
    }

    /// <summary>The tool <paramref name="tool" /> that couldn't run, saying why.</summary>
    public ToolException(string message, string tool, Exception? innerException = null)
        : base(message, innerException)
    {
        Tool = tool;
    }

    /// <summary>The tool, as the command named it; <see langword="null" /> when not known.</summary>
    public string? Tool { get; }

    /// <summary>
    /// What the extractor was doing when the tool failed, as its <see cref="ToolCommand.Purpose" /> said it, on one line;
    /// <see langword="null" /> when it said nothing. A failure's summary leads with it.
    /// </summary>
    public string? Purpose { get; internal set; }
}

/// <summary>A tool that didn't start: it doesn't exist, isn't executable, or its working directory is missing.</summary>
public sealed class ToolNotStartedException : ToolException
{
    /// <summary>What a summary says of one whose tool isn't known.</summary>
    internal const string Unnamed = "A tool could not start";

    /// <summary>A tool that didn't start, for no stated reason.</summary>
    public ToolNotStartedException()
    {
    }

    /// <summary>A tool that didn't start, saying why.</summary>
    public ToolNotStartedException(string message)
        : base(message)
    {
    }

    /// <summary>A tool that didn't start, saying why, because of <paramref name="innerException" />.</summary>
    public ToolNotStartedException(string message, Exception innerException)
        : base(message, innerException)
    {
    }

    /// <summary>The tool <paramref name="tool" />, which didn't start because of <paramref name="innerException" />, saying so.</summary>
    public ToolNotStartedException(string message, string tool, Exception? innerException)
        : base(message, tool, innerException)
    {
    }
}

/// <summary>
/// A tool that ran and failed (exited with a status other than 0), with what it wrote: <see cref="Said" /> is what it
/// said about its failure, which the message ends with.
/// </summary>
public sealed class ToolFailedException : ToolException
{
    /// <summary>What a failure's summary says of one made without the tool's name and exit code.</summary>
    internal const string Unnamed = "A tool failed";

    /// <summary>A failed tool, for no stated reason.</summary>
    public ToolFailedException()
    {
    }

    /// <summary>A failed tool, saying why.</summary>
    public ToolFailedException(string message)
        : base(message)
    {
    }

    /// <summary>A failed tool, saying why, because of <paramref name="innerException" />.</summary>
    public ToolFailedException(string message, Exception innerException)
        : base(message, innerException)
    {
    }

    /// <summary>The tool <paramref name="tool" />, which exited with <paramref name="exitCode" /> after writing these.</summary>
    /// <param name="tool">The tool, as the command named it.</param>
    /// <param name="exitCode">Its exit code.</param>
    /// <param name="stdout">What it wrote to stdout, up to the limit it was held to.</param>
    /// <param name="stderr">The end of what it wrote to stderr, as <see cref="ToolOutput.Stderr" /> keeps it.</param>
    public ToolFailedException(string tool, int exitCode, ReadOnlyMemory<byte> stdout, ReadOnlyMemory<byte> stderr)
        : base(Described(tool, exitCode, stdout, stderr), tool)
    {
        ExitCode = exitCode;
        Stdout = stdout;
        Stderr = stderr;
    }

    /// <summary>The tool's exit code.</summary>
    public int ExitCode { get; }

    /// <summary>What the tool wrote to stdout, up to the limit it was held to.</summary>
    public ReadOnlyMemory<byte> Stdout { get; }

    /// <summary>The end of what the tool wrote to stderr, as <see cref="ToolOutput.Stderr" /> keeps it.</summary>
    public ReadOnlyMemory<byte> Stderr { get; }

    /// <summary>
    /// What the tool said about its failure: the end of its stderr or, for a tool that reports errors on stdout as
    /// Maven and <c>dotnet restore</c> do, of its stdout; its last 3 KiB, from the start of a line, so it fits the
    /// stderr the runner shows. A tool says why it failed last, after its warnings.
    /// </summary>
    public string Said => SaidBy(Stdout, Stderr);

    private static string Described(string tool, int exitCode, ReadOnlyMemory<byte> stdout, ReadOnlyMemory<byte> stderr) =>
        string.Create(CultureInfo.InvariantCulture, $"{tool} exited with exit code {exitCode}: {SaidBy(stdout, stderr)}");

    private static string SaidBy(ReadOnlyMemory<byte> stdout, ReadOnlyMemory<byte> stderr)
    {
        // Stderr says nothing when it is blank, or is only the note that its end was kept and nothing but blank lines of it
        // were; only then is stdout, which can be far longer, read.
        var said = Encoding.UTF8.GetString(stderr.Span);
        var blank = said.StartsWith(ToolRunner.Omitted, StringComparison.Ordinal)
            ? string.IsNullOrWhiteSpace(said[ToolRunner.Omitted.Length..])
            : string.IsNullOrWhiteSpace(said);
        if (blank)
        {
            var written = Encoding.UTF8.GetString(stdout.Span);
            if (!string.IsNullOrWhiteSpace(written))
            {
                said = written;
            }
        }

        return ToolRunner.End(said.TrimStart('\n', '\r'), ToolRunner.ShownBytes);
    }
}

/// <summary>
/// A tool that wrote more to stdout than the extraction may read: not a missing or broken tool, so its message says
/// which setting (the definition's <c>execution.maxOutputBytes</c>) raises the limit, or that none can.
/// </summary>
public sealed class ToolOutputTooLargeException : ToolException
{
    /// <summary>A tool that wrote too much, for no stated reason.</summary>
    public ToolOutputTooLargeException()
    {
    }

    /// <summary>A tool that wrote too much, saying so.</summary>
    public ToolOutputTooLargeException(string message)
        : base(message)
    {
    }

    /// <summary>A tool that wrote too much, saying so, because of <paramref name="innerException" />.</summary>
    public ToolOutputTooLargeException(string message, Exception innerException)
        : base(message, innerException)
    {
    }

    /// <summary>The tool <paramref name="tool" />, which wrote <paramref name="written" /> bytes, past <paramref name="limit" />.</summary>
    /// <param name="tool">The tool, as the command named it.</param>
    /// <param name="limit">The limit it was held to, in bytes.</param>
    /// <param name="written">How much it wrote, or <see langword="null" /> when that was more than <see cref="Contract.MaxStdout" />.</param>
    public ToolOutputTooLargeException(string tool, int limit, long? written)
        : this(tool, limit, written, null)
    {
    }

    /// <summary>
    /// The tool <paramref name="tool" />, which wrote <paramref name="written" /> bytes, past <paramref name="limit" />:
    /// its command's own <see cref="ToolCommand.MaxStdout" /> when <paramref name="extractionLimit" />, the extraction's
    /// limit, is above it.
    /// </summary>
    /// <param name="tool">The tool, as the command named it.</param>
    /// <param name="limit">The limit it was held to, in bytes.</param>
    /// <param name="written">How much it wrote, or <see langword="null" /> when that was more than <see cref="Contract.MaxStdout" />.</param>
    /// <param name="extractionLimit">The extraction's limit when <paramref name="limit" /> is the command's own, lower one; <see langword="null" /> when <paramref name="limit" /> is the extraction's.</param>
    public ToolOutputTooLargeException(string tool, int limit, long? written, int? extractionLimit)
        : base(Described(tool, limit, written, extractionLimit), tool)
    {
        Limit = limit;
        Written = written;
        ExtractionLimit = extractionLimit;
    }

    /// <summary>The limit the tool was held to, in bytes.</summary>
    public int Limit { get; }

    /// <summary>How much the tool wrote, in bytes, or <see langword="null" /> when that was more than <see cref="Contract.MaxStdout" />.</summary>
    public long? Written { get; }

    /// <summary>
    /// The extraction's limit when the command's own, lower <see cref="ToolCommand.MaxStdout" /> was <see cref="Limit" />;
    /// <see langword="null" /> when <see cref="Limit" /> is the extraction's.
    /// </summary>
    public int? ExtractionLimit { get; }

    /// <summary>What a summary says of one whose tool isn't known.</summary>
    internal const string Unnamed = "A tool wrote more to stdout than the extraction may read";

    /// <summary>
    /// What <see cref="Described"/> says, as the SDKs' message: which limit <paramref name="tool" /> wrote past
    /// (<c>over</c>), and which setting raises it.
    /// </summary>
    internal static FailureMessage Worded(string tool, int limit, long? written, int? extractionLimit)
    {
        var args = new Dictionary<string, object>(StringComparer.Ordinal)
        {
            ["tool"] = tool,
            ["setting"] = FailureMessage.OutputSetting,
            ["most"] = (long)Contract.MaxStdout,
        };
        if (written is not { } bytes)
        {
            args["over"] = "most";
        }
        else if (extractionLimit is { } extraction)
        {
            args["over"] = bytes <= extraction ? "command" : "command-and-extraction";
            args["written"] = bytes;
            args["limit"] = (long)limit;
            args["extraction"] = (long)extraction;
        }
        else
        {
            args["over"] = "extraction";
            args["written"] = bytes;
            args["limit"] = (long)limit;
        }

        return new FailureMessage(FailureMessage.ToolOutputTooLarge, args);
    }

    /// <summary>
    /// What <paramref name="tool" /> writing <paramref name="written" /> bytes, over <paramref name="limit" />, says: the
    /// command's own <see cref="ToolCommand.MaxStdout" /> when that was the limit, below <paramref name="extractionLimit" />,
    /// else the definition's <c>execution.maxOutputBytes</c>.
    /// </summary>
    internal static string Described(string tool, int limit, long? written, int? extractionLimit)
    {
        var max = ToolRunner.Size(Contract.MaxStdout);
        if (written is { } over && extractionLimit is { } extraction)
        {
            var held = string.Create(
                CultureInfo.InvariantCulture,
                $"{tool} wrote {over} bytes ({ToolRunner.Size(over)}) to stdout, more than the command's limit of {limit} bytes ({ToolRunner.Size(limit)}), which its MaxStdout sets");
            return over <= extraction
                ? string.Create(CultureInfo.InvariantCulture, $"{held}: set MaxStdout to at least {over} (it may be up to the extraction's limit of {extraction} bytes, {ToolRunner.Size(extraction)})")
                : string.Create(CultureInfo.InvariantCulture, $"{held}: set MaxStdout and execution.maxOutputBytes to at least {over} (execution.maxOutputBytes may be up to {Contract.MaxStdout}, {max})");
        }

        if (written is not { } bytes)
        {
            return string.Create(
                CultureInfo.InvariantCulture,
                $"{tool} wrote more than {Contract.MaxStdout} bytes ({max}) to stdout, the most execution.maxOutputBytes may allow: narrow what the projection extracts (its inputs or execution.scope) or split it into several");
        }

        return string.Create(
            CultureInfo.InvariantCulture,
            $"{tool} wrote {bytes} bytes ({ToolRunner.Size(bytes)}) to stdout, more than the extraction's limit of {limit} bytes ({ToolRunner.Size(limit)}), which execution.maxOutputBytes sets: set execution.maxOutputBytes to at least {bytes} (it may be up to {Contract.MaxStdout}, {max})");
    }
}
