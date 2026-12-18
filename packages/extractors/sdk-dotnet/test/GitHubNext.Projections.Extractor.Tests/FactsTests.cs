using System.Diagnostics.CodeAnalysis;
using System.Reflection;
using System.Text.Json.Nodes;

#pragma warning disable PROJECTIONS0001 // source.location is experimental.

namespace GitHubNext.Projections.Extractor.Tests;

public class FactsTests
{
    private const string Document = """
        {
          "factsVersion": 0,
          "gatherer": {"name": "test-gatherer", "version": "0.8.0"},
          "facts": [
            {"kind": "efcore.entity", "id": "entity:Billing.Invoice", "clrType": "Billing.Invoice", "table": "invoices"},
            {"kind": "source.location", "of": "entity:Billing.Invoice", "path": "src/Billing/Invoice.cs", "line": 12, "addedLater": [1, 2]}
          ]
        }
        """;

    private static string Facts(string facts) => $$"""{"factsVersion": 0, "gatherer": {"name": "g", "version": "1"}, "facts": [{{facts}}]}""";

    [Fact]
    public void AKnownKindIsTypedAndAnUnknownOneKept()
    {
        var facts = Extractor.Facts.Read(Document, SharedFacts.Kinds);

        var location = Assert.Single(facts.OfKind<SourceLocation>());
        Assert.Equal(("entity:Billing.Invoice", "src/Billing/Invoice.cs", 12L, (long?)null), (location.Of, location.Path, location.Line, location.Column));
        var entity = Assert.IsType<UnknownFact>(facts.ById("entity:Billing.Invoice"));
        Assert.Equal("efcore.entity", entity.Kind);
        Assert.Same(entity, facts[0]);
    }

    [Fact]
    public void FactsReadAndWrittenBackAreUnchanged()
    {
        var facts = Extractor.Facts.Read(Document, SharedFacts.Kinds);

        var written = new JsonArray([.. facts.Write()]);

        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(Document)!["facts"], written), written.ToJsonString());
    }

    [Fact]
    public void AReaderThatKnowsNoKindsKeepsEveryFact()
    {
        var facts = Extractor.Facts.Read(Document, FactKinds.Empty);

        Assert.All(facts, fact => Assert.IsType<UnknownFact>(fact));
        Assert.Empty(facts.OfKind<SourceLocation>());
    }

    [Theory]
    [InlineData("""{"kind": "a.b", "id": "x"}, {"kind": "c.d", "id": "x"}""", "Two facts have the id x: a a.b and a c.d")]
    [InlineData("""{"id": "x"}""", "Fact 0 has no kind")]
    [InlineData("""{"kind": "source.location", "of": "x"}""", "Fact 0, a source.location, isn't one: ")]
    [InlineData("null", "Fact 0 has no kind")]
    [InlineData("""{"kind": "source.location", "of": "x", "path": "a.cs", "line": 0}""", "Fact 0, a source.location, isn't one: its line must be at least 1, not 0")]
    [InlineData("""{"kind": "source.location", "of": "", "path": "a.cs"}""", "Fact 0, a source.location, isn't one: its of must have at least 1 characters, not 0")]
    [InlineData("""{"kind": "source.location", "id": "", "of": "x", "path": "a.cs"}""", "Fact 0, a source.location, isn't one: its id must have at least 1 characters, not 0")]
    public void ABrokenDocumentIsAnError(string facts, string message)
    {
        var error = Assert.Throws<FormatException>(() => Extractor.Facts.Read(Facts(facts), SharedFacts.Kinds));

        Assert.StartsWith(message, error.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void AnotherEnvelopeVersionIsAnError() =>
        Assert.Throws<FormatException>(() => Extractor.Facts.Read("""{"factsVersion": 1, "gatherer": {"name": "g", "version": "1"}, "facts": []}""", SharedFacts.Kinds));

    [Fact]
    public void AKindThatRequiresAnIdNeedsOne()
    {
        var kinds = FactKinds.Empty.With<SourceLocation>(SourceLocation.KindName, requiresId: true);

        var error = Assert.Throws<FormatException>(() => Extractor.Facts.Read(Facts("""{"kind": "source.location", "of": "x", "path": "a.cs"}"""), kinds));

        Assert.Equal("Fact 0, a source.location, has no id, which other facts refer to it by", error.Message);
    }

    [Fact]
    public void AnExperimentalKindSaysSo() =>
        Assert.Equal("PROJECTIONS0001", typeof(SourceLocation).GetCustomAttribute<ExperimentalAttribute>()?.DiagnosticId);
}
