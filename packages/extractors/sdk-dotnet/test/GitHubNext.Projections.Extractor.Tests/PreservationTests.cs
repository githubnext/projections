using System.Text.Json;
using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor.Testing;

namespace GitHubNext.Projections.Extractor.Tests;

public class PreservationTests
{
    private static Extraction Read(string json) => JsonSerializer.Deserialize<Extraction>(json)!;

    private const string BuiltIn = """
        {"protocolVersion": 0, "schema": "graph/v0",
         "entities": [{"id": "api", "kind": "service", "label": "api", "data": {"port": 80}},
                      {"id": "db", "kind": "service", "label": "db"}],
         "relationships": [{"id": "calls:api->db", "kind": "calls", "from": "api", "to": "db"}]}
        """;

    [Fact]
    public void ReturnsTheItemsTheExtensionAddsInOrder()
    {
        const string extended = """
            {"protocolVersion": 0, "schema": "graph/v0",
             "entities": [{"id": "queue", "kind": "service", "label": "queue"},
                          {"id": "db", "kind": "service", "label": "db"},
                          {"label": "api", "kind": "service", "data": {"port": 80.0}, "id": "api"},
                          {"id": "cache", "kind": "service", "label": "cache"}],
             "relationships": [{"id": "calls:api->db", "kind": "calls", "from": "api", "to": "db"}]}
            """;

        var composition = Preservation.Compose(() => Read(BuiltIn), () => Read(extended));

        Assert.Equal(["cache", "queue"], composition.Added);
        Assert.Equal(["api", "cache", "db", "queue"], composition.Extraction.Entities.Select(entity => entity.Id));
    }

    [Fact]
    public void AChangedItemFailsUnlessTheBuiltInDocumentsItAsEquivalent()
    {
        var extended = BuiltIn.Replace("\"port\": 80", "\"port\": 8080", StringComparison.Ordinal);

        var error = Assert.Throws<PreservationException>(() => Preservation.Compose(() => Read(BuiltIn), () => Read(extended)));
        var composition = Preservation.Compose(
            () => Read(BuiltIn),
            () => Read(extended),
            (before, after) => JsonNode.DeepEquals(before["label"], after["label"]));

        Assert.Equal("The extension changed built-in item api", error.Message);
        Assert.Empty(composition.Added);
    }

    [Fact]
    public async Task AnExtensionThatDrawsAnotherExtractionWhenRunAgainFails()
    {
        var runs = 0;
        Task<Extraction> Extend() => Task.FromResult(Read(runs++ == 0
            ? BuiltIn
            : BuiltIn.Replace("\"label\": \"db\"}", "\"label\": \"db\"}, {\"id\": \"x\", \"kind\": \"k\", \"label\": \"x\"}", StringComparison.Ordinal)));

        var error = await Assert.ThrowsAsync<PreservationException>(() =>
            Preservation.ComposeAsync(() => Task.FromResult(Read(BuiltIn)), Extend));

        Assert.Equal("The extension is not deterministic", error.Message);
    }

    [Fact]
    public void AnItemTheBuiltInAndTheExtensionShareIsComparedAsTheBuiltInDrewIt()
    {
        var shared = Read(BuiltIn);

        var error = Assert.Throws<PreservationException>(() => Preservation.Compose(
            () => shared,
            () =>
            {
                shared.Entities[0].Label = "gateway";
                return shared;
            }));

        Assert.Equal("The extension changed built-in item api", error.Message);
    }

    [Fact]
    public void AnExtractionTheSdkWouldNotWriteFails()
    {
        var extended = BuiltIn.Replace("\"label\": \"db\"}", "\"label\": \"db\"}, {\"id\": \"\", \"kind\": \"service\", \"label\": \"x\"}", StringComparison.Ordinal);

        var error = Assert.Throws<PreservationException>(() => Preservation.Compose(() => Read(BuiltIn), () => Read(extended)));

        Assert.Equal("An entity's id must be a nonempty string, not \"\"", error.Message);
    }

    [Fact]
    public void AnExtractionWithARelationshipToNothingIsNotWellFormed()
    {
        var extended = BuiltIn.Replace("\"to\": \"db\"}]", "\"to\": \"db\"}, {\"id\": \"calls:api->gone\", \"kind\": \"calls\", \"from\": \"api\", \"to\": \"gone\"}]", StringComparison.Ordinal);

        Assert.Throws<PreservationException>(() => Preservation.Compose(() => Read(BuiltIn), () => Read(extended)));
    }
}
