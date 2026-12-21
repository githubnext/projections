using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractor;
using GitHubNext.Projections.Extractor.Testing;
using GitHubNext.Projections.Extractors.DotnetServices;

namespace GitHubNext.Projections.Extractors.Tests.DotnetServices;

/// <summary>
/// The extension conformance test: the README's Extending example, Fernhollow's house conventions, composed on top of
/// the built-in through the library's and the SDK's public API alone, without changing what the built-in draws.
/// </summary>
/// <remarks>
/// Fernhollow (an invented company) registers its message handlers by scanning an assembly, as Scrutor does, and each
/// handler declares its module with <c>[Module("Billing")]</c>. Its <c>AddFernhollowClient&lt;T&gt;()</c> registers a
/// typed client through a factory, which the container can't see into, though the team knows it creates each client
/// over the shared <c>IChannel</c>.
/// </remarks>
public class ExtendTests
{
    private const string Module = "Fernhollow:Fernhollow.Platform.ModuleAttribute";
    private const string Client = "Fernhollow:Fernhollow.Platform.FernhollowServiceCollectionExtensions::AddFernhollowClient<";
    private const string Channel = "Fernhollow:Fernhollow.Platform.IChannel";
    private const string ClockService = "Fernhollow:Fernhollow.Platform.IClock";
    private const string ParcelHandler = "Fernhollow:Fernhollow.Shipping.ParcelHandler";

    /// <summary>
    /// Each module a handler declares with the attribute <paramref name="attribute"/> is a <c>module</c> that provides
    /// the handler's registrations: the stage's option, which its factory takes.
    /// </summary>
    private static Stage<ServicesContext> Modules(string attribute) => new("fernhollow-modules", context =>
    {
        var provided = context.Registered
            .Select(registered => (registered.Id, Name: context.Model.Type(registered.Registration.Constructed ?? "")?.Attribute(attribute)?.Arguments is [var name, ..] ? name.Text : null))
            .Where(each => each.Name is not null)
            .ToList();
        foreach (var (registration, name) in provided)
        {
            var module = $"fernhollow-module:{name}";
            context.AddEntity(module, "module", name!, []);
            context.Link("provides", module, registration, []);
        }
    });

    /// <summary>Each typed client's factory is an implementation that depends on the shared channel it creates the client over.</summary>
    private static Stage<ServicesContext> Clients() => new("fernhollow-clients", context =>
    {
        var factories = context.Registered
            .Where(registered => registered.Registration.Factory?.Binds.StartsWith(Client, StringComparison.Ordinal) == true)
            .Select(registered => (registered.Id, registered.Registration.Factory!.Shown))
            .ToList();
        var channel = DotnetDi.ServiceId(Channel, DotnetDi.Unkeyed);
        foreach (var (registration, shown) in factories)
        {
            var factory = $"fernhollow-client:{registration}";
            context.AddEntity(factory, DotnetDi.ImplementationKind, shown, new JsonObject { ["factory"] = shown });
            context.Link(DotnetDi.Implements, registration, factory, []);
            var data = new JsonObject { ["parameter"] = "channel", ["injection"] = "factory", ["collection"] = false, ["optional"] = false };
            context.Derive(DotnetDi.DependsOn, factory, channel, "channel", data);
        }
    });

    /// <summary>The host's own service provider supplies the clock, which the collection doesn't hold.</summary>
    private static Stage<ServicesContext> Clock() => new("fernhollow-clock", context =>
        context.Register(Registration.OfType(ClockService, "Singleton", "Fernhollow:Fernhollow.Platform.SystemClock")));

    [Fact]
    public void ConventionsComposeOnTheDefaultsAndKeepTheBuiltInsItems()
    {
        var model = Gathered.Fernhollow();
        var conventions = DotnetDi.Defaults().After(DotnetDi.StageDependencies, Modules(Module), Clients());

        var composition = Preservation.Compose(() => DotnetDi.Draw(model), () => DotnetDi.Draw(model, conventions));
        var extended = composition.Extraction;

        // The modules the handlers declare, each providing its handler's registration.
        const string Invoice =
            "service:Fernhollow:Fernhollow.Platform.IMessageHandler`1[Fernhollow:Fernhollow.Billing.InvoiceIssued]:unkeyed:registration:Fernhollow:Fernhollow.Billing.InvoiceHandler";
        Assert.Equal("module", extended.Entities.Single(entity => entity.Id == "fernhollow-module:Billing").Kind);
        var provides = extended.Relationships.Where(relationship => relationship.Kind == "provides").Select(relationship => (relationship.From, relationship.To)).ToList();
        Assert.Equal(2, provides.Count);
        Assert.Contains(("fernhollow-module:Billing", Invoice), provides);

        // The typed client's factory depends on the channel, which the built-in can't tell.
        const string ClientRegistration =
            "service:Fernhollow:Fernhollow.Shipping.LedgerClient:unkeyed:registration:factory:Fernhollow:Fernhollow.Platform.FernhollowServiceCollectionExtensions::AddFernhollowClient<Fernhollow:Fernhollow.Shipping.LedgerClient>:lambda";
        var factory = $"fernhollow-client:{ClientRegistration}";
        Assert.Equal(
            "lambda in FernhollowServiceCollectionExtensions.AddFernhollowClient<LedgerClient>",
            extended.Entities.Single(entity => entity.Id == factory).Data!["factory"]!.GetValue<string>());
        var depends = Assert.Single(extended.Relationships, relationship => relationship.Kind == DotnetDi.DependsOn && relationship.From == factory);
        Assert.Equal(DotnetDi.ServiceId(Channel, DotnetDi.Unkeyed), depends.To);
        Assert.Equal(Confidence.Derived, depends.Confidence);
        Assert.DoesNotContain(composition.BuiltIn.Relationships, relationship => relationship.Kind == DotnetDi.DependsOn && relationship.From == factory);
    }

    [Fact]
    public void ARegistrationAConventionAddsServesTheContainersConstructorSelection()
    {
        var model = Gathered.Fernhollow();
        var parcel = DotnetDi.ImplementationId(ParcelHandler);
        List<string> Parameters(Extraction extraction) =>
        [
            .. extraction.Relationships
                .Where(relationship => relationship.Kind == DotnetDi.DependsOn && relationship.From == parcel)
                .Select(relationship => relationship.Data!["parameter"]!.GetValue<string>()),
        ];

        Assert.Equal(["channel"], Parameters(DotnetDi.Draw(model)));
        // Registered before the dependencies are drawn, the clock makes the greedier constructor the one the container
        // calls.
        Assert.Equal(["channel", "clock"], Parameters(DotnetDi.Draw(model, DotnetDi.Defaults().Before(DotnetDi.StageDependencies, Clock()))));
        // After them, it is drawn, but the dependencies already are.
        var after = DotnetDi.Draw(model, DotnetDi.Defaults().After(DotnetDi.StageDependencies, Clock()));
        Assert.Equal(["channel"], Parameters(after));
        Assert.Contains(after.Entities, entity => entity.Id == DotnetDi.ServiceId(ClockService, DotnetDi.Unkeyed));
    }

    [Fact]
    public void StagesAreReplacedAndLeftOutByNameAndTakeTheirOptionsFromTheirFactories()
    {
        var model = Gathered.Fernhollow();
        Assert.False(DotnetDi.Draw(model, DotnetDi.Defaults().Without(DotnetDi.StageLimitations)).Metadata!.ContainsKey(DotnetDi.LimitationsKey));

        // Only the handlers' registrations, by a registrations stage of the team's own.
        var handlersOnly = new Stage<ServicesContext>(DotnetDi.StageRegistrations, context =>
        {
            foreach (var registration in context.Model.Registrations.Where(registration => registration.Service.Contains("IMessageHandler`1[", StringComparison.Ordinal)))
            {
                context.Register(registration);
            }
        });
        var replaced = DotnetDi.Draw(model, DotnetDi.Defaults().Replace(DotnetDi.StageRegistrations, handlersOnly));
        Assert.Equal(2, replaced.Entities.Count(entity => entity.Kind == DotnetDi.ServiceKind));

        // A stage's options are fixed when it is made: an attribute that nothing declares draws no module.
        var unknown = DotnetDi.Draw(model, DotnetDi.Defaults().After(DotnetDi.StageDependencies, Modules("Fernhollow:Fernhollow.Platform.Unknown")));
        Assert.DoesNotContain(unknown.Entities, entity => entity.Kind == "module");
        // Each call of a factory makes a stage of its own.
        Assert.NotSame(DotnetDi.Registrations(), DotnetDi.Registrations());
    }
}
