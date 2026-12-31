using System.Text;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Tests;

/// <summary>
/// A failure's summary in the SDK's own words also said as the SDKs' messages
/// (.decisions/0119-producer-words-are-a-catalog-beside-it.md), with the IDs and arguments every SDK emits.
/// </summary>
public class FailureWordsTests
{
    private const string RequestJson = """
        {
          "protocolVersion": 0,
          "projection": {"id": "flags", "definition": {"id": "flags"} },
          "repository": {
            "mode": "in-place", "root": "/repo",
            "revision": {"kind": "commit", "ref": "HEAD", "commit": "0123", "dirty": false}
          },
          "capabilities": {"trusted": true, "network": false}
        }
        """;

    /// <summary>The message <paramref name="id"/> with <paramref name="args"/>, as a report carries it.</summary>
    private static JsonObject Message(string id, JsonObject? args = null) => new() { ["id"] = id, ["args"] = args ?? new JsonObject() };

    /// <summary><paramref name="error"/>'s failure's words, as a report carries them; <see langword="null"/> for none.</summary>
    private static JsonArray? WordsOf(Exception error, Summaries summaries = Summaries.Sdk)
    {
        if (Extractor.Said(error, summaries).Words is not { } words)
        {
            return null;
        }

        var said = new JsonArray();
        foreach (var message in words)
        {
            said.Add((JsonNode)message.Json());
        }

        return said;
    }

    private static void AssertWords(Exception error, params JsonObject[] expected)
    {
        var said = WordsOf(error);
        var wanted = new JsonArray();
        foreach (var message in expected)
        {
            wanted.Add((JsonNode)message);
        }

        Assert.True(JsonNode.DeepEquals(wanted, said), said?.ToJsonString(Words.Unescaped) ?? "no words");
    }

    private static ToolFailedException Failed(string tool, int exitCode) =>
        new(tool, exitCode, ReadOnlyMemory<byte>.Empty, Encoding.UTF8.GetBytes("Authorization: Bearer s3cr3t\n"));

    [Fact]
    public void AFailedToolUnderAPurposeIsThePurposeThenHowItEnded()
    {
        var failed = Failed("dotnet", 1);
        failed.Purpose = "Restoring the packages";

        AssertWords(
            new InvalidOperationException("Cannot restore s3cr3t", failed),
            Message("sdk.purpose-failed", new JsonObject { ["purpose"] = "Restoring the packages" }),
            Message("sdk.tool-exited", new JsonObject { ["tool"] = "dotnet", ["code"] = 1 }));
        Assert.Null(WordsOf(new InvalidOperationException("Cannot restore", failed), Summaries.Messages));
    }

    [Fact]
    public void ASummaryCutToItsBoundHasNoWordsWhichWouldSayMore()
    {
        Exception Purposed(string purpose)
        {
            var failed = Failed("dotnet", 1);
            failed.Purpose = purpose;
            return failed;
        }

        Assert.Equal(2, WordsOf(Purposed("Building"))?.Count);
        var cut = Purposed(string.Concat(Enumerable.Repeat("Building ", 120)));
        Assert.EndsWith("…", Extractor.Summary(cut), StringComparison.Ordinal);
        Assert.Null(WordsOf(cut));
    }

    [Fact]
    public void AToolThatDidNotStartIsSaidByName()
    {
        var missing = Path.Join(Path.GetTempPath(), "projections-no-such-tool");
        var error = Assert.Throws<ToolNotStartedException>(() => new ToolCommand(missing).Run());

        AssertWords(error, Message("sdk.tool-not-started", new JsonObject { ["tool"] = missing }));
    }

    [Fact]
    public void AToolThatFailedOtherwiseOrWroteTooMuchSaysHow()
    {
        AssertWords(new ToolException("Extractor tool stdout is not UTF-8", "dotnet"), Message("sdk.tool-failed", new JsonObject { ["tool"] = "dotnet" }));
        AssertWords(
            new ToolOutputTooLargeException("dotnet", 1000, 1500, 2000),
            Message(
                "sdk.tool-output-too-large",
                new JsonObject
                {
                    ["tool"] = "dotnet",
                    ["setting"] = "MaxStdout",
                    ["most"] = Contract.MaxStdout,
                    ["over"] = "command",
                    ["written"] = 1500,
                    ["limit"] = 1000,
                    ["extraction"] = 2000,
                }));

        // One made without its tool's name says words the catalog has no message for.
        Assert.Null(WordsOf(new ToolFailedException()));
    }

    [Theory]
    [InlineData(1310720, "1.3 MiB")]
    [InlineData(1153433, "1.1 MiB")]
    [InlineData(2097151, "2.0 MiB")]
    [InlineData(3 << 20, "3 MiB")]
    public void ASizeIsSaidInWholeTenthsWithAHalfRoundedUpAsTheCatalogSaysIt(long bytes, string said) =>
        Assert.Equal(said, ToolRunner.Size(bytes));

    [Fact]
    public void AStageThatFailedIsSaidAsItsSummaryQuotesIt()
    {
        AssertWords(
            new StageFailedException("restore", Failed("dotnet", 1)),
            Message("sdk.composition-stage-failed", new JsonObject { ["stage"] = "`restore`" }),
            Message("sdk.tool-exited", new JsonObject { ["tool"] = "dotnet", ["code"] = 1 }));
        AssertWords(
            new StageFailedException("restore", new InvalidOperationException("s3cr3t")),
            Message("sdk.composition-stage-failed-with-type", new JsonObject { ["stage"] = "`restore`", ["type"] = "System.InvalidOperationException" }));
    }

    [Fact]
    public void AnExceptionWithoutOtherWordsSaysTheExtractorFailedWithItsType() =>
        AssertWords(
            new InvalidOperationException("Cannot read s3cr3t.yaml"),
            Message("sdk.extractor-failed-with-type", new JsonObject { ["type"] = "System.InvalidOperationException" }));

    [Fact]
    public async Task AReportCarriesTheSdksWordsButNoneForAnAuthorsFail()
    {
        async Task<JsonNode?> Reported(Exception error)
        {
            using var stdout = new MemoryStream();
            await Extractor.RunAsync(_ => throw error, () => Request.Read(RequestJson), stdout, new StringWriter());
            return JsonNode.Parse(stdout.ToArray())?["failure"];
        }

        var failure = await Reported(new InvalidOperationException("Cannot read s3cr3t.yaml"));
        Assert.Equal("The extractor failed with System.InvalidOperationException", failure?["summary"]?.GetValue<string>());
        Assert.Equal("sdk.extractor-failed-with-type", failure?["words"]?[0]?["id"]?.GetValue<string>());

        var own = await Reported(Extractor.Fail("No App.csproj in the project"));
        Assert.Null(own?["words"]);
    }
}
