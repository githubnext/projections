using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Tests;

public class RequestTests
{
    /// <summary>A request in place at <c>/repo</c>, its repository with <paramref name="more"/> fields.</summary>
    private static string RequestJson(string more = "") => $$"""
        {
          "protocolVersion": 0,
          "projection": {"id": "flags", "definition": {"id": "flags", "inputs": {"file": "flags.yaml"} } },
          "repository": {
            "mode": "in-place", "root": "/repo",
            "revision": {"kind": "commit", "ref": "HEAD", "commit": "0123", "dirty": false}{{more}}
          },
          "capabilities": {"trusted": true, "network": false}
        }
        """;

    private static Entity Team(string id) => new() { Id = id, Kind = "team", Label = id };

    [Theory]
    [InlineData("{", "The extractor request on stdin is not JSON: ")]
    [InlineData("[]", "The extractor request on stdin is not a JSON object")]
    [InlineData("""{"protocolVersion": "0"}""", "The extractor request has protocolVersion \"0\"; this module speaks 0.")]
    [InlineData("{}", "The extractor request has no protocolVersion; this module speaks 0.")]
    public void ARequestThisSdkDoesNotSpeakIsRefused(string text, string message)
    {
        var error = Assert.Throws<FormatException>(() => Request.Read(text));

        Assert.StartsWith(message, error.Message, StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("1e-400")]
    [InlineData("0.5")]
    public void ANumberThatIsNotZeroIsNotThisProtocolEvenWhereADoubleWouldRoundIt(string version) =>
        Assert.Throws<FormatException>(() => Request.Read(RequestJson().Replace("\"protocolVersion\": 0", $"\"protocolVersion\": {version}", StringComparison.Ordinal)));

    [Theory]
    [InlineData("0.0")]
    [InlineData("0e0")]
    [InlineData("0e10")]
    [InlineData("-0")]
    public void ProtocolZeroIsReadHoweverJsonWritesIt(string version)
    {
        var request = Request.Read(RequestJson().Replace("\"protocolVersion\": 0", $"\"protocolVersion\": {version}", StringComparison.Ordinal));

        Assert.Equal(0L, request.ProtocolVersion);
    }

    [Fact]
    public void TheRequestIsKeptAsItWasReceived()
    {
        var json = RequestJson(", \"future\": [1]").Replace("\"protocolVersion\": 0", "\"protocolVersion\": 0.0", StringComparison.Ordinal);

        Assert.Equal(System.Text.Encoding.UTF8.GetBytes(json), Request.Read(json, keepReceivedJson: true).ReceivedJson.ToArray());
        using var stream = new MemoryStream(System.Text.Encoding.UTF8.GetBytes(json));
        Assert.Equal(System.Text.Encoding.UTF8.GetBytes(json), Request.Read(stream, keepReceivedJson: true).ReceivedJson.ToArray());

        // Only a request read keeping it has it, which a request may be hundreds of mebibytes for.
        foreach (var request in new[] { Request.Read(json), System.Text.Json.JsonSerializer.Deserialize<Request>(RequestJson())! })
        {
            var error = Assert.Throws<InvalidOperationException>(() => request.ReceivedJson);
            Assert.Contains("Extractor.Main(extract, keepReceivedJson: true)", error.Message, StringComparison.Ordinal);
        }
    }

    [Fact]
    public void ASubjectGlobWithoutWildcardsChecksScopeButStillOnlyMatchesFiles()
    {
        var listing = Path.GetTempFileName();
        File.WriteAllText(listing, """["app/ci.yml","app/src/b.json"]""");
        try
        {
            var request = Request.Read(RequestJson($$""", "project": "app", "scope": ["app/src"], "files": {"file": {{System.Text.Json.JsonSerializer.Serialize(listing)}}}"""));

            var expected = Assert.Throws<ArgumentException>(() => request.SubjectExists("ci.yml"));
            var actual = Assert.Throws<ArgumentException>(() => request.SubjectMatches("./ci.yml"));
            Assert.Equal(expected.Message, actual.Message);
            Assert.True(request.SubjectMatches("src/b.json"));
            Assert.False(request.SubjectMatches("src/missing.json"));
            Assert.False(request.SubjectMatches("src"));
            Assert.True(request.SubjectMatches("src/*.json"));
            Assert.False(request.SubjectMatches("ci.?ml"));
        }
        finally
        {
            File.Delete(listing);
        }
    }

    [Fact]
    public void AQuestionMarkInASubjectGlobIsOneCharacterBeyondTheBasicPlaneToo()
    {
        var listing = Path.GetTempFileName();
        File.WriteAllText(listing, "[\"\U0001F600.cs\"]");
        try
        {
            var request = Request.Read(RequestJson($$""", "files": {"file": {{System.Text.Json.JsonSerializer.Serialize(listing)}}}"""));

            Assert.True(request.SubjectMatches("?.cs"));
            Assert.False(request.SubjectMatches("??.cs"));
        }
        finally
        {
            File.Delete(listing);
        }
    }

    [Fact]
    public void TheAccessorsAnswerForTheProject()
    {
        var request = Request.Read(RequestJson(", \"project\": \"packages/app\""));

        Assert.Equal(("packages/app", Path.Combine("/repo", "packages", "app")), (request.Project, request.Root));
        Assert.Equal("flags.yaml", request.Inputs["file"]!.GetValue<string>());
        Assert.True(request.Trusted);
        Assert.Null(request.Checkout);
    }

    [Fact]
    public void FinishingPutsItemsInOrderOfIdAndChecksThem()
    {
        var request = Request.Read(RequestJson());
        var extraction = new Extraction { ProtocolVersion = 0, Schema = "graph/v0", Entities = [Team("team:b"), Team("team:a")], Relationships = [] };

        Assert.Equal(["team:a", "team:b"], request.Finish(extraction).Entities.Select(entity => entity.Id));

        extraction.Entities.Add(Team("team:a"));
        var error = Assert.Throws<ArgumentException>(() => request.Finish(extraction));
        Assert.Equal("Two items have the id \"team:a\": \"team:a\" and \"team:a\"; entities and relationships share one set of IDs", error.Message);

        // A duplicate ID names both items, so a reader can find the two declarations: by label, or a relationship's
        // endpoints, and where their first evidence is.
        var located = new Extraction
        {
            ProtocolVersion = 0,
            Schema = "graph/v0",
            Entities = [new() { Id = "a", Kind = "k", Label = "A", Evidence = [new() { Kind = "source", Source = "src/a.ts", Location = new() { Line = 3 } }] }],
            Relationships = [new() { Id = "a", Kind = "k", From = "a", To = "a" }],
        };
        error = Assert.Throws<ArgumentException>(() => request.Finish(located));
        Assert.Equal("Two items have the id \"a\": \"A\" (src/a.ts:3) and \"a\" \u2192 \"a\"; entities and relationships share one set of IDs", error.Message);
    }

    [Fact]
    public void AWarningIsWrittenBesideTheExtraction()
    {
        var request = Request.Read(RequestJson());
        request.Warn(new Diagnostic { Message = "Unused export", Path = "src/a.ts", Line = 3 });
        var extraction = request.Finish(new Extraction { ProtocolVersion = 0, Schema = "graph/v0", Entities = [], Relationships = [] });
        using var output = new MemoryStream();

        request.Write(extraction, output);

        var written = JsonNode.Parse(output.ToArray())!;
        Assert.Equal("src/a.ts", written["warnings"]![0]!["path"]!.GetValue<string>());
        Assert.Equal("src/a.ts:3: Unused export", request.Warnings[0].ToString());
    }

    [Fact]
    public void AFailureIsReportedWithItsFirstError()
    {
        var failure = Extractor.Fail("The build failed", new Diagnostic { Message = "No such type", Path = "src/App.cs", Line = 12, Code = "CS0246" });

        var report = Request.Read(RequestJson()).FailureReport(failure);

        Assert.Equal("CS0246", report["failure"]!["first"]!["code"]!.GetValue<string>());
        Assert.Equal("The build failed. First: src/App.cs:12 CS0246: No such type", failure.Message);
    }

    [Fact]
    public void PathsAreInByteOrderNotUtf16Order()
    {
        string[] paths = ["\uFF5E.txt", "\U0001F600.txt"];

        Assert.Equal(["\uFF5E.txt", "\U0001F600.txt"], paths.Order(ByteOrder.Instance));
        Assert.Equal(["\U0001F600.txt", "\uFF5E.txt"], paths.Order(StringComparer.Ordinal));
    }
}
