using System.Text.Json;
using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Tests;

public class TokensTests
{
    private const string Prose = "The quick brown fox jumps over";

    [Fact]
    public void EstimatesWithTheVersionsDefaultFamily()
    {
        var estimate = Tokens.Estimate("Hello", new TokenSettings("1"));

        Assert.Equal("1", estimate.Estimator);
        Assert.Equal("typical", estimate.Family);
        Assert.InRange(estimate.Estimate, estimate.Low, estimate.High);
    }

    [Fact]
    public void EstimatesForAFamily()
    {
        var estimate = Tokens.Estimate(Prose, new TokenSettings("1", "o200k"));

        Assert.Equal(new TokenEstimate { Estimate = 7, Low = 6, High = 8, Estimator = "1", Family = "o200k" }, estimate);
    }

    [Fact]
    public void EstimatesNothingForEmptyText()
    {
        Assert.Equal(0, Tokens.Estimate("", new TokenSettings("1")).Estimate);
    }

    [Fact]
    public void RejectsAnUnknownVersion()
    {
        var error = Assert.Throws<ArgumentException>(() => Tokens.Estimate("hello", new TokenSettings("0")));

        Assert.Equal("unknown token estimator \"0\"; expected one of 1", error.Message);
    }

    [Fact]
    public void RejectsAnUnknownFamily()
    {
        var error = Assert.Throws<ArgumentException>(() => Tokens.Estimate("hello", new TokenSettings("1", "gpt2")));

        Assert.StartsWith("unknown token family \"gpt2\" in estimator 1; expected one of ", error.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void RequestEstimatesWithTheDefinitionsSettings()
    {
        var request = RequestWith(new JsonObject { ["tokens"] = new JsonObject { ["estimator"] = "1", ["family"] = "claude" } });

        Assert.Equal("claude", request.EstimateTokens(Prose).Family);
        Assert.Equal("o200k", request.EstimateTokens(Prose, "o200k").Family);
    }

    [Fact]
    public void RequestNeedsTheDefinitionToNameAnEstimator()
    {
        var error = Assert.Throws<InvalidOperationException>(() => RequestWith([]).EstimateTokens("hello"));

        Assert.Equal(Messages.Say(Messages.TokensNeedEstimator, ("function", "EstimateTokens")), error.Message);
    }

    private static Request RequestWith(JsonObject definition)
    {
        var request = JsonNode.Parse("""
            {
              "protocolVersion": 0,
              "projection": {"id": "example", "definition": {}},
              "repository": {"mode": "checkout", "revision": {"kind": "commit", "ref": "main", "commit": "0123", "dirty": false}},
              "capabilities": {"trusted": false, "network": false}
            }
            """)!.AsObject();
        request["projection"]!["definition"] = definition;
        return request.Deserialize<Request>()!;
    }
}
