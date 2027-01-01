using System.ComponentModel;
using System.Diagnostics;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// The one recorded place the .NET SDK starts programs, so a run lists what that code started: the tool runner
/// (<see cref="Request.Run(ToolCommand, bool)" />, <see cref="ToolCommand.Run" />), the SDK's own Git and the built-ins
/// written with it all start through <see cref="Start" />. Each start is recorded (<see cref="Started" />), and when the
/// runner asks (<see cref="ReportStarted" />) the extractor reports the record beside its extraction or failure report
/// as <c>started</c> (docs/contracts/extractor-started.md), which the runner adds to its own. The record is an audit
/// trail of that code, not a guarantee: what those programs start, and what third-party libraries start internally, is
/// invisible to it.
/// </summary>
/// <remarks>
/// Run a tool with <see cref="Request.Run(ToolCommand, bool)" />: it checks trust, gives the tool its environment and
/// bounds its output. Use <see cref="Start" /> itself only for what that can't run, such as a program the extractor
/// keeps running while it reads from it.
/// </remarks>
public static class Launch
{
    /// <summary>
    /// The variable the runner sets, to <c>1</c>, when it reads <c>started</c> beside the extraction or failure report:
    /// without it, an extractor reports nothing, as a runner that doesn't read the name would reject it.
    /// </summary>
    public const string ReportStarted = "PROJECTIONS_REPORT_STARTED";

    /// <summary>The most starts one extraction reports: the latest, as a run's log keeps the latest.</summary>
    public const int MaxStarted = 100;

    /// <summary>The most characters of a start's program, purpose, directory or reason reported, so a report stays small.</summary>
    private const int MaxFieldChars = 512;

    /// <summary>The latest <see cref="MaxStarted" /> starts, oldest first.</summary>
    private static readonly List<ProgramStart> Starts = [];

    /// <summary>Guards <see cref="Starts" /> and every start's outcome.</summary>
    private static readonly Lock Record = new();

    /// <summary>
    /// Starts <paramref name="start" /> as <see cref="Process.Start(ProcessStartInfo)" /> does, recorded as started for
    /// <paramref name="purpose" /> (a few words, as <see cref="ToolCommand.Purpose" /> takes them; <see langword="null" />
    /// for none): the process, with <paramref name="started" /> to say how it ended. A program that doesn't start is
    /// recorded as not started, and its error thrown.
    /// </summary>
    /// <example>
    /// <code>
    /// using var git = Launch.Start(new ProcessStartInfo("git", ["status"]) { RedirectStandardOutput = true }, "Reading the status", out var started);
    /// var status = git.StandardOutput.ReadToEnd();
    /// git.WaitForExit();
    /// started.Ended(git.ExitCode);
    /// </code>
    /// </example>
    /// <exception cref="Win32Exception">The program couldn't be started.</exception>
    /// <exception cref="InvalidOperationException">The program couldn't be started, or no process was started.</exception>
    public static Process Start(ProcessStartInfo start, string? purpose, out ProgramStart started)
    {
        ArgumentNullException.ThrowIfNull(start);
        started = Recorded(start.FileName, purpose, start.WorkingDirectory);
        Process? process;
        try
        {
            process = Process.Start(start);
        }
        catch (Exception error) when (error is Win32Exception or IOException or InvalidOperationException or PlatformNotSupportedException)
        {
            started.NotStarted(error.Message);
            throw;
        }

        if (process is null)
        {
            const string Reason = "no process was started";
            started.NotStarted(Reason);
            throw new InvalidOperationException($"Could not start {start.FileName}: {Reason}");
        }

        return process;
    }

    /// <summary>
    /// Records that <paramref name="program" />, to start for <paramref name="purpose" /> in
    /// <paramref name="directory" />, didn't start, for <paramref name="reason" />: for a program the code couldn't find
    /// to start, such as a tool on none of its <c>PATH</c>'s directories.
    /// </summary>
    public static void NotStarted(string program, string? purpose, string? directory, string reason)
    {
        ArgumentNullException.ThrowIfNull(program);
        ArgumentNullException.ThrowIfNull(reason);
        Recorded(program, purpose, directory).NotStarted(reason);
    }

    /// <summary>The programs this process started, oldest first, as <c>started</c> carries them: at most <see cref="MaxStarted" />, the latest.</summary>
    public static IReadOnlyList<StartedProgram> Started()
    {
        lock (Record)
        {
            return [.. Starts.Select(start => start.Snapshot())];
        }
    }

    /// <summary>Whether the runner asked for <c>started</c>: <see cref="ReportStarted" /> is <c>1</c>.</summary>
    public static bool Reporting => Environment.GetEnvironmentVariable(ReportStarted) == "1";

    /// <summary>
    /// Adds <c>started</c> to <paramref name="document" /> (an extraction or a failure report) when the runner asks for
    /// it and there is any; otherwise leaves it as it is, as a runner that doesn't ask would reject the name.
    /// </summary>
    internal static void AddStarted(JsonObject document)
    {
        if (!Reporting)
        {
            return;
        }

        var starts = Started();
        if (starts.Count > 0)
        {
            document["started"] = new JsonArray([.. starts.Select(start => (JsonNode)start.Json())]);
        }
    }

    /// <summary><paramref name="text" />, cut to <see cref="MaxFieldChars" /> characters (Unicode scalar values, as the other SDKs count them) with an ellipsis.</summary>
    internal static string Cut(string text)
    {
        var kept = 0;
        var characters = 0;
        foreach (var rune in text.EnumerateRunes())
        {
            if (characters == MaxFieldChars)
            {
                return string.Concat(text.AsSpan(0, kept), "\u2026");
            }

            kept += rune.Utf16SequenceLength;
            characters++;
        }

        return text;
    }

    /// <summary>
    /// Records a start of <paramref name="program" /> for <paramref name="purpose" /> in <paramref name="directory" />
    /// (this process's when none, and relative to it when relative), running until its handle says otherwise.
    /// </summary>
    private static ProgramStart Recorded(string program, string? purpose, string? directory)
    {
        var spoken = purpose?.Trim();
        var started = new ProgramStart(
            Cut(program),
            string.IsNullOrEmpty(spoken) ? null : Cut(spoken),
            Cut(Path.GetFullPath(string.IsNullOrEmpty(directory) ? Directory.GetCurrentDirectory() : directory)));
        lock (Record)
        {
            Starts.Add(started);
            if (Starts.Count > MaxStarted)
            {
                Starts.RemoveRange(0, Starts.Count - MaxStarted);
            }
        }

        return started;
    }

    /// <summary>Sets a start's outcome under the record's lock, so <see cref="Started" /> never sees half of one.</summary>
    internal static void Locked(Action set)
    {
        lock (Record)
        {
            set();
        }
    }
}

/// <summary>A start <see cref="Launch.Start" /> recorded, which the code that made it says the end of.</summary>
public sealed class ProgramStart
{
    private readonly string program;
    private readonly string? purpose;
    private readonly string directory;
    private string outcome = StartedProgram.Running;
    private int? exitCode;
    private string? reason;

    internal ProgramStart(string program, string? purpose, string directory)
    {
        this.program = program;
        this.purpose = purpose;
        this.directory = directory;
    }

    /// <summary>Whether nothing has said how it ended yet.</summary>
    public bool Running
    {
        get
        {
            var running = false;
            Launch.Locked(() => running = outcome == StartedProgram.Running);
            return running;
        }
    }

    /// <summary>It exited with <paramref name="exitCode" />.</summary>
    public void Ended(int exitCode) => Set(StartedProgram.Exited, exitCode, null);

    /// <summary>The code that started it stopped it (it wrote too much, or wasn't needed any more).</summary>
    public void Stopped() => Set(StartedProgram.Stopped, null, null);

    /// <summary>It couldn't start, for <paramref name="reason" />.</summary>
    public void NotStarted(string reason)
    {
        ArgumentNullException.ThrowIfNull(reason);
        Set(StartedProgram.NotStarted, null, Launch.Cut(reason));
    }

    /// <summary>This start as <see cref="Launch.Started" /> lists it; call it holding the record's lock.</summary>
    internal StartedProgram Snapshot() => new(program, purpose, directory, outcome, exitCode, reason);

    private void Set(string outcome, int? exitCode, string? reason) =>
        Launch.Locked(() => (this.outcome, this.exitCode, this.reason) = (outcome, exitCode, reason));
}

/// <summary>
/// A program the SDK started, as <c>started</c> carries it (docs/contracts/extractor-started.md).
/// </summary>
/// <param name="Program">The program as started: the resolved path when the SDK resolved one, else the name as given.</param>
/// <param name="Purpose">What the code was doing by starting it, in its words; <see langword="null" /> when it gave none.</param>
/// <param name="Directory">The absolute directory it ran in.</param>
/// <param name="Outcome">How it went: <see cref="Running" />, <see cref="Exited" />, <see cref="NotStarted" /> or <see cref="Stopped" />.</param>
/// <param name="ExitCode">Its exit code, when it <see cref="Exited" />.</param>
/// <param name="Reason">Why it didn't start, when it is <see cref="NotStarted" />.</param>
public sealed record StartedProgram(string Program, string? Purpose, string Directory, string Outcome, int? ExitCode, string? Reason)
{
    /// <summary>Not seen to end.</summary>
    public const string Running = "running";

    /// <summary>Exited, with its <see cref="ExitCode" />.</summary>
    public const string Exited = "exited";

    /// <summary>Couldn't start, for its <see cref="Reason" />.</summary>
    public const string NotStarted = "not-started";

    /// <summary>Stopped by the code that started it.</summary>
    public const string Stopped = "stopped";

    /// <summary>This start as <c>started</c> carries it, its fields in the contract's order.</summary>
    internal JsonObject Json()
    {
        var json = new JsonObject { ["program"] = Program };
        if (Purpose is not null)
        {
            json["purpose"] = Purpose;
        }

        json["directory"] = Directory;
        json["outcome"] = Outcome;
        if (ExitCode is { } code)
        {
            json["exitCode"] = code;
        }

        if (Reason is not null)
        {
            json["reason"] = Reason;
        }

        return json;
    }
}
