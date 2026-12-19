using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>
/// A failures case: an extractor run as <see cref="Extractor.MainAsync"/> runs one, on the case's request, that warns
/// and then fails as the case says, or throws its exception, each message's the one around the next's. Its answer is
/// the failure report it wrote on stdout and its exit code.
/// </summary>
internal static class FailuresFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        using var stdout = new MemoryStream();
        using var stderr = new StringWriter();
        var exit = Extractor.RunAsync(
                request => Task.FromResult(Failing(request, testCase)),
                () => Request.Read(testCase["stdin"]!.ToJsonString()),
                stdout,
                stderr)
            .GetAwaiter()
            .GetResult();
        return new JsonObject { ["exit"] = exit, ["report"] = JsonNode.Parse(stdout.ToArray()) };
    }

    private static Extraction Failing(Request request, JsonObject testCase)
    {
        foreach (var warning in testCase["warnings"]?.AsArray() ?? [])
        {
            request.Warn(ProtocolFamily.Diagnostic(warning));
        }

        if (testCase["fail"] is JsonArray fail)
        {
            throw Extractor.Fail(fail[0]!.GetValue<string>(), fail.Count > 1 ? ProtocolFamily.Diagnostic(fail[1]) : null);
        }

        var messages = testCase["raise"]!.AsArray().Select(message => message!.GetValue<string>()).ToList();
        Exception? raised = null;
        for (var index = messages.Count - 1; index >= 0; index--)
        {
            raised = new InvalidOperationException(messages[index], raised);
        }

        throw raised!;
    }
}
