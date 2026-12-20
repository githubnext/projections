using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization;
using GitHubNext.Projections.Extractors.Dotnet;
using Helper = Projections.Dotnet.Facts;

namespace GitHubNext.Projections.Extractor.Tests;

/// <summary>
/// The helper and the .NET extractors agree on their private format: what the helper's writer types
/// (dotnet-support/helper/FactKinds.cs, compiled in here) write, the extractors' reader reads, field for field. Both are
/// generated from the same schemas, and ship together, so this is all the compatibility the format needs.
/// </summary>
public class HelperAgreementTests
{
    private static readonly FactKinds Every = DiFacts.Kinds.With(EfCoreFacts.Kinds).With(ApiFacts.Kinds);

    private static IEnumerable<Type> Written(string space) =>
        typeof(Helper.SourceLocation).Assembly.GetTypes().Where(type => type.Namespace == space && type.IsClass && !type.IsNested);

    private static SortedSet<string> Fields(Type type) =>
        new(type.GetProperties(BindingFlags.Public | BindingFlags.Instance)
            .Select(property => property.GetCustomAttribute<JsonPropertyNameAttribute>()?.Name)
            .OfType<string>(), StringComparer.Ordinal);

    [Fact]
    public void EveryKindAndRecordTheHelperWritesTheReaderReadsWithTheSameFields()
    {
        var reader = typeof(Fact).Assembly.GetTypes().Where(type => type.Namespace == typeof(Fact).Namespace && !type.IsNested).ToDictionary(type => type.Name);

        var helper = Written(typeof(Helper.SourceLocation).Namespace!).ToList();

        Assert.NotEmpty(helper);
        foreach (var written in helper)
        {
            Assert.True(reader.TryGetValue(written.Name, out var read), $"The reader has no {written.Name}");
            var readFields = Fields(read);
            // A kind's reader holds `kind` and `id` in Fact.
            if (read.IsSubclassOf(typeof(Fact)))
            {
                readFields.UnionWith(["kind", "id"]);
            }

            var writtenFields = Fields(written);
            // Only a source.location, which no other fact refers to, is written without an ID.
            if (written == typeof(Helper.SourceLocation))
            {
                readFields.Remove("id");
            }

            Assert.Equal(readFields, writtenFields);
        }
    }

    [Fact]
    public void WhatTheHelperWritesIsReadTypedAndWrittenBackUnchanged()
    {
        object[] written =
        [
            new Helper.EfCoreTable { Id = "table:[null,\"orders\"]", Name = "orders" },
            new Helper.EfCoreColumn
            {
                Id = "table:[null,\"orders\"]:column:\"Id\"", Table = "table:[null,\"orders\"]", Name = "Id", StoreType = "INTEGER", Nullable = false,
                ValueGeneration = ["OnAdd"],
            },
            new Helper.DiRegistration
            {
                Id = "registration:0", Index = 0, Service = "A:A.IClock", Lifetime = "Singleton", Keyed = false, Key = "unkeyed", Binding = "factory",
                Factory = new Helper.Factory { Binds = "A:A.Composition::Services:lambda", Shown = "lambda in Composition.Services" },
            },
            new Helper.DiType
            {
                Id = "A:A.Clock", Label = "A.Clock", Name = "Clock", Namespace = "A", Assembly = "A", OpenGeneric = false, BaseTypes = [], Interfaces = [],
                Attributes =
                [
                    new Helper.AttributeData
                    {
                        Type = "A:A.ModuleAttribute",
                        Arguments = [new Helper.Constant { Type = "System.Private.CoreLib:System.String", Value = null }],
                        Named = new() { ["Ceiling"] = new Helper.Constant { Type = "System.Private.CoreLib:System.Single", Value = "Infinity" } },
                    },
                ],
                Constructors = [[]],
            },
            new Helper.ApiSymbol
            {
                Id = "symbol:A.Clock.Max", Symbol = "field", Name = "Max", Parent = "symbol:A.Clock", Signature = "public const int Max = 3",
                Contract = Contract(),
            },
            new Helper.SourceLocation { Of = "table:[null,\"orders\"]", Path = "Data/Orders.cs", Line = 3 },
        ];
        var json = new JsonArray([.. written.Select(fact => JsonSerializer.SerializeToNode(fact, fact.GetType()))]);
        var document = new JsonObject { ["factsVersion"] = 0, ["gatherer"] = new JsonObject { ["name"] = "dotnet-helper", ["version"] = "test" }, ["facts"] = json };

        var facts = Facts.Read(document.ToJsonString(), Every);

        Assert.DoesNotContain(facts, fact => fact is UnknownFact);
        Assert.Equal("lambda in Composition.Services", Assert.Single(facts.OfKind<DiRegistration>()).Factory!.Shown);
        Assert.True(JsonNode.DeepEquals(json, new JsonArray([.. facts.Write()])));

        // A constant whose value is null is written with it, as null, and read as null.
        var constant = json.Single(fact => (string?)fact!["kind"] == "di.type")!["attributes"]![0]!["arguments"]![0]!.AsObject();
        Assert.True(constant.TryGetPropertyValue("value", out var value) && value is null);
        Assert.Null(Assert.Single(facts.OfKind<DiType>()).Attributes[0].Arguments[0].Value);
        // A symbol's contract is read as the object the helper wrote.
        Assert.True(JsonNode.DeepEquals(Contract(), Assert.Single(facts.OfKind<ApiSymbol>()).Contract));
    }

    /// <summary>A constant field's <c>api/v0</c> contract.</summary>
    private static JsonObject Contract() => new()
    {
        ["declaration"] = "constant",
        ["term"] = "const",
        ["visibility"] = "public",
        ["static"] = true,
        ["type"] = new JsonObject { ["text"] = "int" },
        ["value"] = "3",
    };
}
