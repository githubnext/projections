using System.Text.Json;

namespace GitHubNext.Projections.Extractor.Tests;

public sealed class ProcessesTests
{
    [Fact]
    public void AToolsOutputIsKept()
    {
        var output = Shell("echo hello", "echo a warning 1>&2").Run();

        Assert.Equal("hello", output.Stdout.TrimEnd());
        Assert.Equal("a warning", output.Stderr.TrimEnd());
    }

    [Fact]
    public void AFailedToolSaysWhy()
    {
        var failed = Assert.Throws<ToolFailedException>(() => Shell("echo progress", "echo error: it broke 1>&2", "exit 3").Run());

        Assert.Equal(3, failed.ExitCode);
        Assert.Equal("error: it broke", failed.Said.TrimEnd());
        Assert.EndsWith("exited with exit code 3: " + failed.Said, failed.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void AToolOverItsLimitSaysHowMuchItWrote()
    {
        var command = Shell("echo " + new string('x', 3000));

        var over = Assert.Throws<ToolOutputTooLargeException>(() => new ToolCommand(command.Tool, command.Arguments) { MaxStdout = 1024 }.Run());
        Assert.Equal(1024, over.Limit);
        Assert.InRange(over.Written!.Value, 3001, 3002);
        Assert.Contains("set execution.maxOutputBytes to at least", over.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void AToolThatDoesNotExistDoesNotStart()
    {
        var missing = Path.Join(Path.GetTempPath(), "projections-no-such-tool");

        var error = Assert.Throws<ToolNotStartedException>(() => new ToolCommand(missing).Run());
        Assert.Equal($"Could not start {missing}", error.Message);
    }

    [Fact]
    public void AToolGetsTheBaseEnvironmentAndTheGrantedVariablesAlone()
    {
        var request = Request(trusted: true, """{"environment": ["PROJECTIONS_GRANTED"]}""").WithProcessEnvironment(new Dictionary<string, string>
        {
            ["PATH"] = Environment.GetEnvironmentVariable("PATH") ?? "",
            ["PROJECTIONS_GRANTED"] = "granted",
            ["PROJECTIONS_NOT_GRANTED"] = "leaked",
        });

        var script = OperatingSystem.IsWindows()
            ? Shell("if defined PROJECTIONS_NOT_GRANTED (echo leaked) else (echo %PROJECTIONS_GRANTED% %TZ%)")
            : Shell("echo ${PROJECTIONS_NOT_GRANTED:-$PROJECTIONS_GRANTED} $TZ");
        var output = request.Run(new ToolCommand(script.Tool, script.Arguments) { WorkingDirectory = Path.GetTempPath() });

        Assert.Equal("granted UTC", output.Stdout.TrimEnd());
        Assert.Equal(["PROJECTIONS_GRANTED"], request.GrantedVariables);
    }

    [Fact]
    public void AnUntrustedRunRunsNoTool()
    {
        var request = Request(trusted: false, "{}");

        var refused = Assert.Throws<InvalidOperationException>(() => request.Run(Shell("exit 0")));
        Assert.Equal("p executes ecosystem tools or repository code; review it and pass --trust.", refused.Message);
    }

    [Theory]
    [InlineData("{}", Contract.DefaultStdout)]
    [InlineData("""{"maxOutputBytes": 1000}""", 1000)]
    [InlineData("""{"maxOutputBytes": 18446744073709551615}""", Contract.MaxStdout)]
    public void TheDefinitionBoundsAToolsOutput(string execution, int limit) =>
        Assert.Equal(limit, Request(trusted: true, execution).MaxToolOutput);

    [Theory]
    [InlineData("short", 10, "short")]
    [InlineData("one\ntwo\nthree\n", 8, "[earlier output omitted]\nthree\n")]
    [InlineData("one\ntwo\n", 4, "[earlier output omitted]\ntwo\n")]
    // A line the cut falls inside is left out: its end alone could be a URL's password without its `://`.
    [InlineData("ééé", 3, "[earlier output omitted]\n")]
    [InlineData("x https://user:secret@example.test failed", 20, "[earlier output omitted]\n")]
    public void TheEndOfALongTextStartsAtALine(string text, int maximum, string end) =>
        Assert.Equal(end, ToolRunner.End(text, maximum));

    /// <summary>The system's shell running <paramref name="lines" />, one after another.</summary>
    private static ToolCommand Shell(params string[] lines) =>
        OperatingSystem.IsWindows()
            ? new ToolCommand(Path.Join(Environment.SystemDirectory, "cmd.exe"), "/d", "/c", string.Join(" & ", lines.Select(line => line.Replace("exit ", "exit /b ", StringComparison.Ordinal))))
            : new ToolCommand("/bin/sh", "-c", string.Join("\n", lines));

    private static Request Request(bool trusted, string execution)
    {
        var root = JsonSerializer.Serialize(Path.GetTempPath());
        var trust = JsonSerializer.Serialize(trusted);
        return JsonSerializer.Deserialize<Request>($$$"""
            {"protocolVersion": 0, "projection": {"id": "p", "definition": {"id": "p", "execution": {{{execution}}}}},
             "repository": {"mode": "in-place", "root": {{{root}}},
                            "revision": {"kind": "commit", "ref": "HEAD", "commit": "0123", "dirty": false}},
             "capabilities": {"trusted": {{{trust}}}, "network": false}}
            """)!;
    }
}
