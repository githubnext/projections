namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A tool to run, without a shell: the program and its arguments, where it runs, what it reads on stdin, its
/// environment and how much it may write to stdout. Run it through the request (<see cref="Request.Run(ToolCommand, bool)" />),
/// which checks trust and gives it the base environment and the variables the definition grants, or on its own with
/// <see cref="Run" />.
/// </summary>
/// <example>
/// <code>
/// var output = request.Run(new ToolCommand("dotnet", "list", "package", "--format", "json") { Stdin = "" });
/// </code>
/// </example>
public sealed class ToolCommand
{
    /// <summary>A command running <paramref name="tool" /> with <paramref name="arguments" />.</summary>
    /// <param name="tool">The program: a path, or a name found on <c>PATH</c>.</param>
    /// <param name="arguments">Its arguments, each passed as is.</param>
    public ToolCommand(string tool, params IEnumerable<string> arguments)
    {
        ArgumentNullException.ThrowIfNull(tool);
        ArgumentNullException.ThrowIfNull(arguments);
        Tool = tool;
        Arguments = [.. arguments];
    }

    /// <summary>The program: a path, or a name found on <c>PATH</c>.</summary>
    public string Tool { get; }

    /// <summary>The program's arguments, each passed as is.</summary>
    public IReadOnlyList<string> Arguments { get; }

    /// <summary>
    /// The directory the tool runs in: through the request, the project's directory unless this says otherwise; on its
    /// own, this process's current directory.
    /// </summary>
    public string? WorkingDirectory { get; init; }

    /// <summary>
    /// What the tool reads on stdin, as UTF-8; nothing when <see langword="null" /> and <see cref="StdinBytes" /> is too.
    /// Set this or <see cref="StdinBytes" />, not both.
    /// </summary>
    public string? Stdin { get; init; }

    /// <summary>
    /// What the tool reads on stdin, as the UTF-8 bytes given, written as they are: for input the extractor already holds
    /// as bytes (<see cref="Request.ReceivedJson" />), which <see cref="Stdin" /> would decode and encode again. Set this or
    /// <see cref="Stdin" />, not both.
    /// </summary>
    public ReadOnlyMemory<byte>? StdinBytes { get; init; }

    /// <summary>
    /// The tool's environment variables: through the request, set over the base environment and the definition's
    /// grants; on its own, exactly these.
    /// </summary>
    public IReadOnlyDictionary<string, string> Environment { get; init; } = new Dictionary<string, string>();

    /// <summary>
    /// The most the tool may write to stdout, in bytes: <see cref="Contract.DefaultStdout" /> unless this says otherwise,
    /// never more than <see cref="Contract.MaxStdout" />, and, through the request, never more than its
    /// <see cref="Request.MaxToolOutput" />.
    /// </summary>
    public int? MaxStdout { get; init; }

    /// <summary>
    /// What the extractor is doing by running the tool, in your words: when it fails, the failure's summary leads with
    /// it, whichever <see cref="Summaries"/> the extractor chose (<c>Purpose = "Reading the project's packages"</c> gives
    /// <c>Reading the project's packages failed: dotnet exited with exit code 1</c>). The summary is shared beyond the
    /// run's log: you are responsible for it holding no tool output and no secret. It is said on one line, its whitespace
    /// runs made single spaces; a blank one is none.
    /// </summary>
    public string? Purpose { get; init; }

    /// <summary>
    /// Runs the tool as this command says, with exactly its <see cref="Environment" />, and waits for it to exit.
    /// </summary>
    /// <returns>Its stdout, and the end of its stderr.</returns>
    /// <exception cref="ToolNotStartedException">The tool didn't start.</exception>
    /// <exception cref="ToolFailedException">The tool exited with a status other than 0.</exception>
    /// <exception cref="ToolOutputTooLargeException">The tool wrote more than <see cref="MaxStdout" /> to stdout.</exception>
    /// <exception cref="ToolException">The tool's stdout isn't UTF-8.</exception>
    /// <exception cref="InvalidOperationException">Both <see cref="Stdin" /> and <see cref="StdinBytes" /> are set.</exception>
    public ToolOutput Run() =>
        Purposed(() => ToolRunner.Run(
            Tool,
            Arguments,
            WorkingDirectory ?? Directory.GetCurrentDirectory(),
            Input(),
            Environment,
            MaxStdout ?? Contract.DefaultStdout,
            Purpose,
            MaxStdout < Contract.MaxStdout ? Contract.MaxStdout : null));

    /// <summary>
    /// What <paramref name="run" /> returns; a <see cref="ToolException" /> it throws says this command's
    /// <see cref="Purpose" />, on one line, when it has one.
    /// </summary>
    internal ToolOutput Purposed(Func<ToolOutput> run)
    {
        try
        {
            return run();
        }
        catch (ToolException error) when (OneLine(Purpose) is { } purpose)
        {
            error.Purpose = purpose;
            throw;
        }
    }

    /// <summary><paramref name="purpose" /> on one line, its whitespace runs made single spaces; <see langword="null" /> when nothing is left.</summary>
    private static string? OneLine(string? purpose)
    {
        var words = purpose?.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries) ?? [];
        return words.Length == 0 ? null : string.Join(' ', words);
    }

    /// <summary>The UTF-8 bytes the tool reads on stdin: <see cref="StdinBytes" />, else <see cref="Stdin" /> encoded, else none.</summary>
    /// <exception cref="InvalidOperationException">Both are set.</exception>
    internal ReadOnlyMemory<byte> Input()
    {
        if (StdinBytes is { } bytes)
        {
            return Stdin is null
                ? bytes
                : throw new InvalidOperationException("A tool's stdin is Stdin or StdinBytes, not both");
        }

        return Stdin is null ? ReadOnlyMemory<byte>.Empty : System.Text.Encoding.UTF8.GetBytes(Stdin);
    }
}
