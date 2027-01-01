using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A started case: an extractor run as a process of its own through <see cref="Extractor.Run(Func{Request, Extraction}, bool, Summaries)"/>,
/// with the runner's <see cref="Launch.ReportStarted"/> when the case reports, that runs each of the case's tools with
/// the tool runner and then writes an extraction with no items. Its answer is its exit code and the document it wrote.
/// </summary>
internal static class StartedFamily
{
    /// <summary>The environment variable that hands the case to the extractor this driver runs as.</summary>
    private const string Case = "PROJECTIONS_CONFORMANCE_CASE";

    /// <summary>The argument that runs this driver as the case's extractor.</summary>
    internal const string Argument = "--started";

    internal static JsonNode? Answer(JsonObject testCase)
    {
        var start = new ProcessStartInfo(Environment.ProcessPath!)
        {
            RedirectStandardInput = true,
            RedirectStandardOutput = true,
            UseShellExecute = false,
        };
        // Run with `dotnet`, the driver is its assembly.
        if (Path.GetFileNameWithoutExtension(Environment.ProcessPath) == "dotnet")
        {
            start.ArgumentList.Add(typeof(StartedFamily).Assembly.Location);
        }

        start.ArgumentList.Add(Argument);
        start.Environment[Case] = testCase.ToJsonString();
        start.Environment.Remove(Launch.ReportStarted);
        if (testCase["report"]?.GetValue<bool>() == true)
        {
            start.Environment[Launch.ReportStarted] = "1";
        }

        using var process = Process.Start(start) ?? throw new InvalidOperationException("the extractor didn't start");
        process.StandardInput.Write(testCase["stdin"]!.ToJsonString());
        process.StandardInput.Close();
        var stdout = process.StandardOutput.ReadToEnd();
        process.WaitForExit();
        return new JsonObject { ["exit"] = process.ExitCode, ["document"] = JsonNode.Parse(stdout) };
    }

    /// <summary>
    /// The case's extractor, run as this process: it runs each tool with the tool runner, in the project's directory,
    /// with no trust check, given its purpose when it has one, then writes an extraction with no items; the first tool
    /// that fails fails it, uncaught. Its exit code.
    /// </summary>
    internal static int Starting()
    {
        var testCase = JsonNode.Parse(Environment.GetEnvironmentVariable(Case)!)!.AsObject();
        return Extractor.Run(request =>
        {
            foreach (var tool in testCase["tools"]!.AsArray())
            {
                var command = tool!["command"]!.AsArray().Select(word => word!.GetValue<string>()).ToList();
                request.Run(new ToolCommand(command[0], command.Skip(1)) { Purpose = tool["purpose"]?.GetValue<string>() }, requireTrust: false);
            }

            var fields = new JsonObject
            {
                ["protocolVersion"] = Contract.ProtocolVersion,
                ["schema"] = Contract.DefaultSchema,
                ["entities"] = new JsonArray(),
                ["relationships"] = new JsonArray(),
            };
            return fields.Deserialize<Extraction>() ?? throw new InvalidOperationException("the extraction is null");
        });
    }
}
