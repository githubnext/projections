using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Tests;

public sealed class GenerationsTests : IDisposable
{
    private const string Text = "sha256:982d9e3eb996f559e633f4d194def3761d909f5a3b647d1a851fead67c32c9d1";

    private readonly string _directory = Directory.CreateTempSubdirectory("generations-tests-").FullName;

    public void Dispose() => Directory.Delete(_directory, recursive: true);

    [Fact]
    public void PartsAreHashedExceptTheModel()
    {
        var basis = Basis.Of(new Dictionary<string, string> { ["source"] = "text", ["model"] = "m1" });

        Assert.Equal(Text, basis["source"]);
        Assert.Equal("m1", basis["model"]);
        Assert.Equal("sha256:1db69fd72ae7dfb4a3dd35ddceacb3d47321fb707e54b265b94b41c909e18d40", Basis.Digest(basis));
    }

    [Fact]
    public void JsonPartsAreHashedAsCanonicalJson()
    {
        var parts = new Dictionary<string, JsonNode?>
        {
            ["prompt"] = new JsonObject { ["template"] = "Summarize {x}", ["examples"] = new JsonArray(1, 2) },
            ["source"] = "text",
        };

        Assert.Equal("sha256:d45631b93d9221218ae9fe42021f25632cbbab2e0e1a73a005de413a0a7cad5a", Basis.Of(parts)["prompt"]);
    }

    [Fact]
    public void VerbatimNamesThePartsKeptAsWritten()
    {
        var basis = Basis.Of(new Dictionary<string, string> { ["pinned"] = "v3", ["model"] = "m1" }, verbatim: ["pinned"]);

        Assert.Equal("v3", basis["pinned"]);
        Assert.StartsWith("sha256:", basis["model"], StringComparison.Ordinal);
    }

    [Theory]
    [InlineData(0, "A basis has 1 to 16 parts, not 0")]
    [InlineData(17, "A basis has 1 to 16 parts, not 17")]
    public void ABasisHasOneToSixteenParts(int count, string message)
    {
        var parts = Enumerable.Range(0, count).ToDictionary(index => $"p{index}", index => $"{index}");

        Assert.Equal(message, Assert.Throws<ArgumentException>(() => Basis.Of(parts)).Message);
    }

    [Fact]
    public void AnInvalidPartIsAnError()
    {
        Assert.Equal(
            "Basis part \"1st\": a letter, then up to 63 letters, digits, _ or -",
            Assert.Throws<ArgumentException>(() => Basis.Of(new Dictionary<string, string> { ["1st"] = "x" })).Message);
        Assert.Equal(
            "Basis part model is kept verbatim, so it must be a nonempty string of at most 256 bytes",
            Assert.Throws<ArgumentException>(() => Basis.Of(new Dictionary<string, JsonNode?> { ["model"] = 3 })).Message);
        Assert.Throws<ArgumentException>(() => Basis.Of(new Dictionary<string, string> { ["model"] = new string('é', 129) }));
    }

    [Fact]
    public void AStoredValueIsReusedForItsPathAndBasisAlone()
    {
        var basis = Basis.Of(new Dictionary<string, string> { ["source"] = "text", ["model"] = "m1" });
        var other = Basis.Of(new Dictionary<string, string> { ["source"] = "text", ["model"] = "m2" });
        var store = Read(
            "{\"path\": \"/data/summary\", \"basis\":",
            "",
            "[1]",
            $$$"""{"path":"/data/summary","basis":"{{{Basis.Digest(basis)}}}","value":{"text":"A summary"}}""",
            $$"""{"path":"/data/empty","basis":"{{Basis.Digest(basis)}}","value":null}""");

        Assert.Equal(2, store.Count);
        Assert.Equal("A summary", store.Get("/data/summary", basis)?["text"]?.GetValue<string>());
        Assert.Null(store.Get("/data/summary", other));
        Assert.Null(store.Get("/data/title", basis));
        Assert.True(store.TryGet("/data/empty", basis, out var empty));
        Assert.Null(empty);
        Assert.Equal("new", store.Generate("/data/summary", other, () => "new")?.GetValue<string>());
        Assert.Null(store.Generate("/data/empty", basis, () => "new"));
    }

    [Fact]
    public void AMissingStoreIsEmpty()
    {
        Assert.Equal(0, Generations.Read(RequestNaming(Path.Join(_directory, "missing.jsonl"))).Count);
        Assert.Equal(0, Generations.Read(RequestNaming(null)).Count);
    }

    private Generations Read(params string[] lines)
    {
        var file = Path.Join(_directory, "generations.jsonl");
        File.WriteAllText(file, string.Join('\n', lines) + "\n");
        return Generations.Read(RequestNaming(file));
    }

    private static Request RequestNaming(string? file)
    {
        var request = JsonSerializer.Deserialize<Request>("""
            {
              "protocolVersion": 0,
              "projection": {"id": "p", "definition": {"id": "p"}},
              "repository": {"mode": "full", "revision": {"kind": "commit", "ref": "main", "commit": "0123", "dirty": false}},
              "capabilities": {"trusted": false, "network": false}
            }
            """)!;
        request.Generations = file is null ? null : new GenerationSnapshot { File = file };
        return request;
    }
}
