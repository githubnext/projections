using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractors.Dotnet;

namespace GitHubNext.Projections.Extractor.Tests;

public class FactKindsTests
{
    private static string Document(string facts) => $$"""{"factsVersion": 0, "gatherer": {"name": "dotnet-helper", "version": "0.8.0"}, "facts": [{{facts}}]}""";

    private const string Services = """
        {"kind": "di.registration", "id": "registration:0", "index": 0, "service": "Fixture:Fixture.IGreeter", "lifetime": "Scoped",
         "keyed": false, "key": "unkeyed", "binding": "type", "implementation": "Fixture:Fixture.Greeter"},
        {"kind": "di.type", "id": "Fixture:Fixture.Greeter", "label": "Fixture.Greeter", "name": "Greeter", "namespace": "Fixture",
         "assembly": "Fixture", "openGeneric": false, "baseTypes": [], "interfaces": ["Fixture:Fixture.IGreeter"],
         "attributes": [{"type": "Larkspur:Larkspur.Composition.LarkspurModuleAttribute",
                         "arguments": [{"type": "System.Private.CoreLib:System.String", "value": "billing"}],
                         "named": {"Lifetime": {"type": "Larkspur:Larkspur.Lifetime", "value": "Scoped"}}}],
         "constructors": [[{"name": "clock", "position": 0, "optional": false, "key": "unkeyed", "type": "Fixture:Fixture.IClock", "collection": false}]]},
        {"kind": "source.location", "of": "Fixture:Fixture.Greeter", "path": "src/Greeter.cs", "line": 3}
        """;

    [Fact]
    public void ServiceFactsAreTypedWithTheirAttributesAsTypedConstants()
    {
        var facts = Facts.Read(Document(Services), DiFacts.Kinds);

        var registration = Assert.Single(facts.OfKind<DiRegistration>());
        var greeter = facts.ById<DiType>(registration.Implementation!)!;
        var module = Assert.Single(greeter.Attributes);
        Assert.Equal(("System.Private.CoreLib:System.String", "billing"), (module.Arguments[0].Type, module.Arguments[0].Value!.GetValue<string>()));
        Assert.Equal("Larkspur:Larkspur.Lifetime", module.Named["Lifetime"].Type);
        Assert.Equal("Fixture:Fixture.IClock", greeter.Constructors![0][0].Type);
        Assert.Single(facts.OfKind<SourceLocation>());
    }

    [Fact]
    public void EachExtractorKeepsTheKindsOfAnotherAsTheyWereRead()
    {
        var facts = Facts.Read(Document(Services), EfCoreFacts.Kinds);

        Assert.Equal(2, facts.OfType<UnknownFact>().Count());
        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(Document(Services))!["facts"], new JsonArray([.. facts.Write()])));
    }

    [Fact]
    public void TheRelationalAndEntityModelsAreLinkedById()
    {
        var facts = Facts.Read(Document("""
            {"kind": "efcore.table", "id": "table:[null,\"orders\"]", "name": "orders"},
            {"kind": "efcore.column", "id": "table:[null,\"orders\"]:column:\"Id\"", "table": "table:[null,\"orders\"]", "name": "Id",
             "storeType": "INTEGER", "nullable": false, "valueGeneration": ["OnAdd"]},
            {"kind": "efcore.entity", "id": "entity:Shop.Order", "clrType": "Shop.Order", "name": "Shop.Order", "tables": ["table:[null,\"orders\"]"]},
            {"kind": "efcore.property", "id": "property:[\"Shop.Order\",\"Id\"]", "entity": "entity:Shop.Order", "name": "Id", "clrType": "System.Int32",
             "columns": ["table:[null,\"orders\"]:column:\"Id\""]}
            """), EfCoreFacts.Kinds);

        var property = Assert.Single(facts.OfKind<EfCoreProperty>());
        var column = facts.ById<EfCoreColumn>(Assert.Single(property.Columns))!;
        Assert.Equal("orders", facts.ById<EfCoreTable>(column.Table)!.Name);
        Assert.Equal("Shop.Order", facts.ById<EfCoreEntity>(property.Entity)!.ClrType);
    }

    [Fact]
    public void ASymbolsContractIsKeptAsTheDrawnItemsDataHoldsIt()
    {
        var facts = Facts.Read(Document("""
            {"kind": "api.assembly", "id": "api:Fixture", "name": "Fixture"},
            {"kind": "api.symbol", "id": "api:Fixture:T:Fixture.Greeter", "symbol": "type", "name": "Greeter", "parent": "api:Fixture",
             "signature": "public class Fixture.Greeter", "contract": {"declaration": "class", "term": "Fixture.Greeter", "visibility": "public", "native": {"x": [1]}}}
            """), ApiFacts.Kinds);

        Assert.Equal([1], Assert.Single(facts.OfKind<ApiSymbol>()).Contract["native"]!["x"]!.AsArray().Select(item => item!.GetValue<int>()));
    }

    [Fact]
    public void TheRecordsAKindHoldsKeepTheFieldsTheyDontKnow()
    {
        var document = Document("""
            {"kind": "di.registration", "id": "registration:0", "index": 0, "service": "s", "lifetime": "Scoped", "keyed": false,
             "binding": "factory", "factory": {"binds": "Fixture:Composition::Services:lambda", "shown": "lambda", "async": true}},
            {"kind": "di.type", "id": "A:A.T", "label": "A.T", "name": "T", "assembly": "A", "openGeneric": false, "baseTypes": [],
             "interfaces": [], "attributes": [{"type": "A:A.X", "arguments": [{"type": "A:A.Y", "value": 1, "label": "1"}], "named": {},
             "inherited": false}], "constructors": [[{"position": 0, "optional": false, "type": "A:A.C", "collection": false, "scope": "root"}]]}
            """);

        var facts = Facts.Read(document, DiFacts.Kinds);

        Assert.True(JsonNode.DeepEquals(JsonNode.Parse(document)!["facts"], new JsonArray([.. facts.Write()])));
        Assert.True(Assert.Single(facts.OfKind<DiRegistration>()).Factory!.Unknown!.ContainsKey("async"));
    }

    [Theory]
    [InlineData("""{"kind": "efcore.table", "id": "table:x", "name": ""}""",
        "Fact 0, a efcore.table, isn't one: its name must have at least 1 characters, not 0")]
    [InlineData("""{"kind": "efcore.key", "id": "k", "table": "t", "name": "PK", "primary": true, "columns": ["Id", ""]}""",
        "Fact 0, a efcore.key, isn't one: its columns[1] must have at least 1 characters, not 0")]
    [InlineData("""
        {"kind": "di.registration", "id": "registration:0", "index": 0, "service": "s", "lifetime": "Scoped", "keyed": false,
         "binding": "factory", "factory": {"binds": "", "shown": "lambda"}}
        """, "Fact 0, a di.registration, isn't one: its factory.binds must have at least 1 characters, not 0")]
    [InlineData("""
        {"kind": "di.type", "id": "A:A.T", "label": "A.T", "name": "T", "assembly": "A", "openGeneric": false, "baseTypes": [],
         "interfaces": [], "attributes": [{"type": "A:A.X", "arguments": [], "named": {"Name": {"type": "", "value": 1}}}],
         "constructors": [[{"position": -1, "optional": false, "type": "A:A.C", "collection": false}]]}
        """, "Fact 0, a di.type, isn't one: its attributes[0].named[Name].type must have at least 1 characters, not 0")]
    [InlineData("""
        {"kind": "di.type", "id": "A:A.T", "label": "A.T", "name": "T", "assembly": "A", "openGeneric": false, "baseTypes": [],
         "interfaces": [], "attributes": [], "constructors": [[{"position": -1, "optional": false, "type": "A:A.C", "collection": false}]]}
        """, "Fact 0, a di.type, isn't one: its constructors[0][0].position must be at least 0, not -1")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": null}
        """, "Fact 0, a api.symbol, isn't one: contract is null")]
    [InlineData("""
        {"kind": "di.registration", "id": "registration:0", "index": 0, "service": "s", "lifetime": "Scoped", "keyed": false,
         "binding": "bogus"}
        """, "Fact 0, a di.registration, isn't one: its binding must be one of \"type\", \"instance\", \"factory\", not \"bogus\"")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "bogus", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {}}
        """, "Fact 0, a api.symbol, isn't one: its symbol must be one of \"type\", \"method\", \"property\", \"field\", \"event\", not \"bogus\"")]
    [InlineData("""{"kind": "efcore.key", "id": "k", "table": "t", "name": "PK", "primary": true, "columns": ["Id", null]}""",
        "Fact 0, a efcore.key, isn't one: its columns[1] is null, which its schema doesn't allow")]
    [InlineData("""
        {"kind": "di.type", "id": "A:A.T", "label": "A.T", "name": "T", "assembly": "A", "openGeneric": false, "baseTypes": [],
         "interfaces": [], "attributes": [null]}
        """, "Fact 0, a di.type, isn't one: its attributes[0] is null, which its schema doesn't allow")]
    [InlineData("""
        {"kind": "di.type", "id": "A:A.T", "label": "A.T", "name": "T", "assembly": "A", "openGeneric": false, "baseTypes": [],
         "interfaces": [], "attributes": [{"type": "A:A.X", "arguments": [], "named": {"Name": null}}]}
        """, "Fact 0, a di.type, isn't one: its attributes[0].named[Name] is null, which its schema doesn't allow")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {"declaration": "class", "term": "A.T"}}
        """, "Fact 0, a api.symbol, isn't one: its contract must have visibility")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {"declaration": "class", "term": "A.T", "visibility": "internal"}}
        """, "Fact 0, a api.symbol, isn't one: its contract.visibility must be one of \"public\", \"protected\", not \"internal\"")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {"declaration": "class", "term": "A.T", "visibility": "public", "static": "yes"}}
        """, "Fact 0, a api.symbol, isn't one: its contract.static must be a JSON boolean, not \"yes\"")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {"declaration": "class", "term": 1, "visibility": "public"}}
        """, "Fact 0, a api.symbol, isn't one: its contract.term must be a JSON string, not 1")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {"declaration": "class", "term": "", "visibility": "public"}}
        """, "Fact 0, a api.symbol, isn't one: its contract.term must have at least 1 characters, not 0")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {"declaration": "class", "term": "A.T", "visibility": null}}
        """, "Fact 0, a api.symbol, isn't one: its contract.visibility is null, which its schema doesn't allow")]
    [InlineData("""
        {"kind": "api.symbol", "id": "api:A:T:A.T", "symbol": "type", "name": "T", "parent": "api:A", "signature": "public class A.T",
         "contract": {"declaration": "class", "term": "A.T", "visibility": "public", "static": null}}
        """, "Fact 0, a api.symbol, isn't one: its contract.static is null, which its schema doesn't allow")]
    public void AKindsConstraintsAreCheckedThroughEveryRecordListAndMapItHolds(string fact, string message)
    {
        var kinds = DiFacts.Kinds.With(EfCoreFacts.Kinds).With(ApiFacts.Kinds);

        var error = Assert.Throws<FormatException>(() => Facts.Read(Document(fact), kinds));

        Assert.StartsWith(message, error.Message, StringComparison.Ordinal);
    }
}
