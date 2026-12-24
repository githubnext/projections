using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Tests;

public class ExactNumbersTests
{
    [Fact]
    public void AFractionalDecimalIsReadAsTheDoubleItIsNearest()
    {
        var extraction = new Extraction
        {
            ProtocolVersion = 0,
            Schema = "graph/v0",
            Entities = [],
            Relationships = [],
            Metadata = new JsonObject { ["near"] = 9007199254740992.5m, ["safe"] = 1.5m, ["integral"] = 9007199254740993m },
        };
        ExactNumbers.Write(extraction);
        var expected = JsonNode.Parse(
            """{"near":{"exactNumber":"9.007199254740992e+15"},"safe":1.5,"integral":{"exactNumber":"9007199254740993"}}""");
        Assert.True(JsonNode.DeepEquals(expected, extraction.Metadata), extraction.Metadata!.ToJsonString());
        Assert.Equal(["exactNumber"], extraction.ReservedForms!);
    }
}
