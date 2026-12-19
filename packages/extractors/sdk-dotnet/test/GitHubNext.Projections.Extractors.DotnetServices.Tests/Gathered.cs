using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractors.DotnetServices;

namespace GitHubNext.Projections.Extractors.Tests.DotnetServices;

/// <summary>
/// The service collection the .NET helper read from the Fernhollow fixture (<c>fixtures/fernhollow.facts.json</c>,
/// pinned by dotnet-di's native output test), built as the library's public model: the tests use its public API alone,
/// and dotnet-di's native output test covers how the library itself reads the helper's facts.
/// </summary>
internal static class Gathered
{
    /// <summary>Where the test's fixtures are copied.</summary>
    public static string Fixture(string name) => Path.Combine(AppContext.BaseDirectory, "fixtures", name);

    /// <summary>Fernhollow's service collection.</summary>
    public static ServicesModel Fernhollow()
    {
        var facts = JsonNode.Parse(File.ReadAllText(Fixture("fernhollow.facts.json")))!["facts"]!.AsArray().Select(fact => fact!.AsObject()).ToList();
        IEnumerable<JsonObject> OfKind(string kind) => facts.Where(fact => Text(fact, "kind") == kind);
        return new ServicesModel
        {
            Registrations =
            [
                .. OfKind("di.registration").OrderBy(fact => fact["index"]!.GetValue<long>()).Select(fact => new Registration(Text(fact, "service")!, Text(fact, "lifetime")!)
                {
                    Keyed = fact["keyed"]!.GetValue<bool>(),
                    Key = Text(fact, "key"),
                    KeyLabel = Text(fact, "keyLabel"),
                    KeyType = Text(fact, "keyType"),
                    Binding = Text(fact, "binding"),
                    Implementation = Text(fact, "implementation"),
                    Factory = fact["factory"] is JsonObject factory ? new Factory(Text(factory, "binds")!, Text(factory, "shown")!) : null,
                }),
            ],
            Types = OfKind("di.type").ToDictionary(
                fact => Text(fact, "id")!,
                fact => new DescribedType(Text(fact, "label")!, Text(fact, "name")!, Text(fact, "assembly")!)
                {
                    Namespace = Text(fact, "namespace"),
                    OpenGeneric = fact["openGeneric"]!.GetValue<bool>(),
                    BaseTypes = Texts(fact["baseTypes"]),
                    Interfaces = Texts(fact["interfaces"]),
                    Attributes = [.. fact["attributes"]!.AsArray().Select(attribute => Attribute(attribute!.AsObject()))],
                    Constructors = fact["constructors"]?.AsArray().Select(constructor => (IReadOnlyList<ConstructorParameter>)[.. constructor!.AsArray().Select(parameter => Parameter(parameter!.AsObject()))]).ToList(),
                },
                StringComparer.Ordinal),
        };
    }

    private static AttributeUse Attribute(JsonObject attribute) => new(
        Text(attribute, "type")!,
        [.. attribute["arguments"]!.AsArray().Select(argument => Constant(argument!.AsObject()))],
        attribute["named"]!.AsObject().ToDictionary(named => named.Key, named => Constant(named.Value!.AsObject()), StringComparer.Ordinal));

    private static TypedConstant Constant(JsonObject constant) => new(Text(constant, "type")!, constant["value"]?.DeepClone());

    private static ConstructorParameter Parameter(JsonObject parameter) => new(
        Text(parameter, "name"),
        parameter["position"]!.GetValue<int>(),
        parameter["optional"]!.GetValue<bool>(),
        Text(parameter, "key"),
        Text(parameter, "type")!,
        Text(parameter, "definition"),
        parameter["collection"]!.GetValue<bool>());

    private static string? Text(JsonObject fact, string name) => fact[name]?.GetValue<string>();

    private static List<string> Texts(JsonNode? items) => [.. items!.AsArray().Select(item => item!.GetValue<string>())];
}
