using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>A processes case: its tool run with its limit, and what was kept, or what the failed tool said.</summary>
internal static class ProcessesFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        var argv = testCase["argv"]!.AsArray().Select(part => part!.GetValue<string>()).ToList();
        var command = new ToolCommand(argv[0], argv.Skip(1))
        {
            WorkingDirectory = Path.GetTempPath(),
            MaxStdout = testCase["limit"]?.GetValue<int>() ?? Contract.DefaultStdout,
        };
        try
        {
            var output = command.Run();
            return new JsonObject { ["stdout"] = output.Stdout, ["stderr"] = output.Stderr };
        }
        catch (ToolFailedException failure)
        {
            return new JsonObject { ["said"] = failure.Said };
        }
    }
}
