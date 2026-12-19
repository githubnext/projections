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

    /// <summary>What the tool reads on stdin, as UTF-8; nothing when <see langword="null" />.</summary>
    public string? Stdin { get; init; }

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
    /// Runs the tool as this command says, with exactly its <see cref="Environment" />, and waits for it to exit.
    /// </summary>
    /// <returns>Its stdout, and the end of its stderr.</returns>
    /// <exception cref="ToolNotStartedException">The tool didn't start.</exception>
    /// <exception cref="ToolFailedException">The tool exited with a status other than 0.</exception>
    /// <exception cref="ToolOutputTooLargeException">The tool wrote more than <see cref="MaxStdout" /> to stdout.</exception>
    /// <exception cref="ToolException">The tool's stdout isn't UTF-8.</exception>
    public ToolOutput Run() =>
        ToolRunner.Run(
            Tool,
            Arguments,
            WorkingDirectory ?? Directory.GetCurrentDirectory(),
            Stdin,
            Environment,
            MaxStdout ?? Contract.DefaultStdout);
}
