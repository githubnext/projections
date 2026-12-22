using System.Text.Json;
using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor;
using GitHubNext.Projections.Extractors.DotnetServices;

namespace GitHubNext.Projections.Extractors.Tests.DotnetServices;

public class DefaultsTests
{
    private const string Retry = "Fernhollow:Fernhollow.Platform.RetryAttribute";

    [Fact]
    public void TheDefaultsDrawWhatDotnetDiDrawsFromTheHelpersFacts()
    {
        var drawn = JsonSerializer.SerializeToNode(DotnetDi.Draw(Gathered.Fernhollow()));
        var pinned = JsonNode.Parse(File.ReadAllText(Gathered.Fixture("fernhollow.json")))!.AsObject();
        // The extractor's entry says it is present when it writes the extraction, after the stages draw it.
        pinned.Remove("presence");

        Assert.True(JsonNode.DeepEquals(pinned, drawn), drawn!.ToJsonString());
    }

    [Fact]
    public void AnAttributesArgumentsAreTypedConstants()
    {
        var retry = Gathered.Fernhollow().Types.Values.Select(type => type.Attribute(Retry)).Single(attribute => attribute is not null)!;

        Assert.Equal("System.Private.CoreLib:System.Single", retry.Named["Ceiling"].Type);
        Assert.Equal("Infinity", retry.Named["Ceiling"].Text);
        var delays = retry.Arguments[1];
        Assert.Equal("System.Private.CoreLib:System.Double[]", delays.Type);
        Assert.Null(delays.Text);
        Assert.Equal(["System.Private.CoreLib:System.Double"], delays.Items!.Select(item => item.Type).Distinct());
        Assert.Equal(1.5, delays.Items![0].Value!.GetValue<double>());
        Assert.Equal("-Infinity", delays.Items[^1].Text);
        Assert.Null(retry.Named["Ceiling"].Items);
        // Items are what Value holds, whoever builds the constant.
        var built = new TypedConstant("System.Private.CoreLib:System.Int32[]", new JsonArray(new JsonObject { ["type"] = "System.Private.CoreLib:System.Int32", ["value"] = 4 }));
        Assert.Equal(4, Assert.Single(built.Items!).Value!.GetValue<int>());
        Assert.Null((built with { Value = "x" }).Items);
        Assert.Null(Assert.Single(new TypedConstant("T[]", new JsonArray(new JsonObject { ["type"] = "T", ["value"] = null })).Items!).Value);
        Assert.Throws<FormatException>(() => new TypedConstant("T[]", new JsonArray(new JsonObject { ["type"] = "T" })).Items);
    }

    [Fact]
    public void ARelationshipsEndsAreWrittenAsDotnetWritesAJsonArray()
    {
        Assert.Equal(
            """edge:dependsOn:["implementation:A:A.Greeter","service:A:A.IRepository\u00601:unkeyed","repository"]""",
            DotnetDi.EdgeId("dependsOn", "implementation:A:A.Greeter", "service:A:A.IRepository`1:unkeyed", "repository"));
        Assert.Equal(
            """edge:implements:["k{\u0022a\u0022:1}\u002B\u003Cb\u003E\u0026\u0027c\u0027\\d\n\u0001\u00E9\uD83D\uDE00","x"]""",
            DotnetDi.EdgeId("implements", "k{\"a\":1}+<b>&'c'\\d\n\u0001é😀", "x"));
    }

    /// <summary>A <c>Greeter</c> that a constructor asks an <c>IClock</c> of, each registered by its type.</summary>
    private static ServicesModel Greeter()
    {
        DescribedType Type(string name, IReadOnlyList<IReadOnlyList<ConstructorParameter>>? constructors) =>
            new($"A.{name}", name, "A") { Namespace = "A", Constructors = constructors };
        var clock = new ConstructorParameter("clock", 0, Optional: false, DotnetDi.Unkeyed, "A:A.IClock", Definition: null, Collection: false);
        return new ServicesModel
        {
            Registrations = [Registration.OfType("A:A.IClock", "Singleton", "A:A.Clock"), Registration.OfType("A:A.IGreeter", "Scoped", "A:A.Greeter")],
            Types = new Dictionary<string, DescribedType>(StringComparer.Ordinal)
            {
                ["A:A.IClock"] = Type("IClock", null),
                ["A:A.Clock"] = Type("Clock", [[]]),
                ["A:A.IGreeter"] = Type("IGreeter", null),
                ["A:A.Greeter"] = Type("Greeter", [[clock]]),
            },
        };
    }

    /// <summary>The IDs of <paramref name="extraction"/>'s relationships of <paramref name="kind"/>, after checking each one's ends are drawn.</summary>
    private static List<string> Relationships(Extraction extraction, string kind)
    {
        var entities = extraction.Entities.Select(entity => entity.Id).ToHashSet(StringComparer.Ordinal);
        Assert.All(extraction.Relationships, relationship => Assert.True(entities.Contains(relationship.From) && entities.Contains(relationship.To), relationship.Id));
        return [.. extraction.Relationships.Where(relationship => relationship.Kind == kind).Select(relationship => relationship.Id)];
    }

    [Fact]
    public void WhatAStageRemovesServesAndDrawsNothingAfterIt()
    {
        var clock = DotnetDi.ServiceId("A:A.IClock", DotnetDi.Unkeyed);
        Assert.Single(Relationships(DotnetDi.Draw(Greeter()), DotnetDi.DependsOn));

        // A service a stage removes serves no constructor, so the one that asks for it can't be called.
        var withoutClock = DotnetDi.Defaults().Before(DotnetDi.StageDependencies, new Stage<ServicesContext>("no-clock", context => context.Remove(clock)));
        var extraction = DotnetDi.Draw(Greeter(), withoutClock);
        Assert.Empty(Relationships(extraction, DotnetDi.DependsOn));
        Assert.Equal("""["A:A.Greeter"]""", extraction.Metadata![DotnetDi.UnconstructableImplementations]!.ToJsonString());

        // Registered again, it is drawn again, and serves again.
        var again = DotnetDi.Defaults().Before(DotnetDi.StageImplementations, new Stage<ServicesContext>("clock-again", context =>
        {
            context.Remove(clock);
            context.Register(Registration.OfType("A:A.IClock", "Singleton", "A:A.Clock"));
        }));
        extraction = DotnetDi.Draw(Greeter(), again);
        Assert.Single(Relationships(extraction, DotnetDi.DependsOn));
        Assert.Contains(extraction.Entities, entity => entity.Id == clock);

        // Registered again with another implementation, the service has only the new registration, which alone feeds the
        // later stages.
        var replaced = DotnetDi.Defaults().Before(DotnetDi.StageImplementations, new Stage<ServicesContext>("other-clock", context =>
        {
            context.Remove(clock);
            context.Register(Registration.OfType("A:A.IClock", "Singleton", "A:A.OtherClock"));
        }));
        extraction = DotnetDi.Draw(Greeter(), replaced);
        Assert.Equal(
            [$"{clock}:registration:A:A.OtherClock"],
            extraction.Entities.Where(entity => entity.Kind == DotnetDi.RegistrationKind && entity.Id.StartsWith(clock, StringComparison.Ordinal)).Select(entity => entity.Id));
        Assert.DoesNotContain(extraction.Entities, entity => entity.Id == DotnetDi.ImplementationId("A:A.Clock"));
        var ordinal = Assert.Single(extraction.Relationships, relationship => relationship.From == clock && relationship.Kind == DotnetDi.RegistrationRelationship);
        Assert.Equal(0, ordinal.Data!["ordinal"]!.GetValue<int>());

        // Without the implementations it would draw them from, it draws no dependencies.
        Assert.Empty(Relationships(DotnetDi.Draw(Greeter(), DotnetDi.Defaults().Without(DotnetDi.StageImplementations)), DotnetDi.DependsOn));
    }

    [Fact]
    public void AppConfigurationIsStringValuesForTheApplicationsOwnKeys()
    {
        DotnetDi.CheckAppConfiguration(new JsonObject { ["IdentityUrl"] = "http://localhost", ["ConnectionStrings:Catalog"] = "Host=localhost" });
        string Error(JsonNode? configuration) => Assert.Throws<ExtractorFailedException>(() => DotnetDi.CheckAppConfiguration(configuration)).Message;
        Assert.Contains("must be an object", Error(new JsonArray("IdentityUrl")), StringComparison.Ordinal);
        Assert.Contains("must be an object", Error(null), StringComparison.Ordinal);
        Assert.Contains("Retries must be a string", Error(new JsonObject { ["Retries"] = 3 }), StringComparison.Ordinal);
        Assert.Contains("is a host setting", Error(new JsonObject { ["ENVIRONMENT"] = "Production" }), StringComparison.Ordinal);
        Assert.Contains("empty key", Error(new JsonObject { [""] = "x" }), StringComparison.Ordinal);
        // The shared summary is the built-in's own words; the key, which the definition chose, is the first error's.
        var hosted = Assert.Throws<ExtractorFailedException>(() => DotnetDi.CheckAppConfiguration(new JsonObject { ["ENVIRONMENT"] = "Production" }));
        Assert.Equal(
            "inputs.appConfiguration sets a host setting, not the application's configuration: leave it out, and set the environment with inputs.environment",
            hosted.Summary);
        Assert.Contains("ENVIRONMENT", hosted.First?.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void ARegistrationThatBindsNothingDrawsNothing()
    {
        var skipping = new Stage<ServicesContext>("skipping", context =>
        {
            Assert.Throws<InvalidOperationException>(() => context.Register(new Registration("A:A.IAudit", "Singleton")));
            context.Register(Registration.OfType("A:A.IAudit", "Singleton", "A:A.Audit"));
        });

        var extraction = DotnetDi.Draw(Greeter(), DotnetDi.Defaults().After(DotnetDi.StageRegistrations, skipping));

        Assert.Single(extraction.Entities, entity => entity.Id == DotnetDi.ServiceId("A:A.IAudit", DotnetDi.Unkeyed));
        var link = Assert.Single(extraction.Relationships, relationship => relationship.From == DotnetDi.ServiceId("A:A.IAudit", DotnetDi.Unkeyed));
        Assert.Equal(0, link.Data!["ordinal"]!.GetValue<int>());
    }

    [Fact]
    public void ALinkDrawnAgainIsDrawnOnce()
    {
        // An extension's stage draws the implementation link the built-in's stage draws after it.
        var early = new Stage<ServicesContext>("early", context =>
            context.Implementation(context.Registered.Single(registered => registered.Registration.Service == "A:A.IClock").Id, "A:A.Clock"));

        var extraction = DotnetDi.Draw(Greeter(), DotnetDi.Defaults().Before(DotnetDi.StageImplementations, early));

        Assert.Single(extraction.Relationships, relationship => relationship.Kind == DotnetDi.Implements && relationship.To == DotnetDi.ImplementationId("A:A.Clock"));
        Assert.Equal(extraction.Relationships.Count, extraction.Relationships.Select(relationship => relationship.Id).Distinct().Count());
    }

    [Fact]
    public void AStageChangesAnEntitysLabelOrDataButNeverItsId()
    {
        var clock = DotnetDi.ServiceId("A:A.IClock", DotnetDi.Unkeyed);
        var annotate = new Stage<ServicesContext>("annotate", context =>
        {
            var copy = context.Entity(clock)!;
            copy.Id = "renamed";
            copy.Data!["module"] = "Time";
            Assert.True(context.Change(clock, label: "The clock", data: copy.Data));
            Assert.False(context.Change("missing", label: "x"));
        });

        var extraction = DotnetDi.Draw(Greeter(), DotnetDi.Defaults().After(DotnetDi.StageLimitations, annotate));

        var drawn = Assert.Single(extraction.Entities, entity => entity.Id == clock);
        Assert.Equal("The clock", drawn.Label);
        Assert.Equal("Time", drawn.Data!["module"]!.GetValue<string>());
        Assert.DoesNotContain(extraction.Entities, entity => entity.Id == "renamed");
        Assert.Single(Relationships(extraction, DotnetDi.DependsOn));
    }
}
