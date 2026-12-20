using System.Text.Json.Nodes;
using GitHubNext.Projections.Extractors.Dotnet;

namespace GitHubNext.Projections.Extractors.DotnetServices;

/// <summary>
/// An application's service collection, as the .NET helper read it from the application's own
/// Microsoft.Extensions.DependencyInjection: each registration as the container holds it (<see cref="Registrations"/>,
/// in the collection's order) and the facts of each type they name (<see cref="Types"/>, by ID). What a team's own
/// conventions register (an <c>AddAcme…()</c> extension method, assembly scanning) is already there, since it ran. A
/// stage reads it from <see cref="ServicesContext.Model"/>; its types are this extractor's public API.
/// </summary>
/// <remarks>
/// A type's ID is its assembly's simple name and full name (<c>Fixture:Fixture.Message</c>), with a closed generic
/// type's arguments in brackets (<c>Fixture:Fixture.Repository`1[Fixture:Fixture.Customer]</c>).
/// </remarks>
public sealed class ServicesModel
{
    /// <summary>The registrations, in the collection's order.</summary>
    public IReadOnlyList<Registration> Registrations { get; init; } = [];

    /// <summary>The facts of each type the registrations name, by ID: each service and implementation type is described.</summary>
    public IReadOnlyDictionary<string, DescribedType> Types { get; init; } = new Dictionary<string, DescribedType>(StringComparer.Ordinal);

    /// <summary>The facts of the type <paramref name="id"/>, or null when the helper didn't describe it.</summary>
    /// <param name="id">The type's ID.</param>
    public DescribedType? Type(string id) => Types.GetValueOrDefault(id);

    /// <summary>The model the <c>di.</c> facts the helper gathered describe.</summary>
    internal static ServicesModel Of(Facts facts) => new()
    {
        Registrations =
        [
            .. facts.OfKind<DiRegistration>().OrderBy(registration => registration.Index).Select(registration => new Registration(registration.Service, registration.Lifetime)
            {
                Keyed = registration.Keyed,
                Key = registration.Key,
                KeyLabel = registration.KeyLabel,
                KeyType = registration.KeyType,
                Binding = registration.Binding,
                Implementation = registration.Implementation,
                Factory = registration.Factory is { } factory ? new Factory(factory.Binds, factory.Shown) : null,
            }),
        ],
        Types = facts.OfKind<DiType>().ToDictionary(
            type => type.Id!,
            type => new DescribedType(type.Label, type.Name, type.Assembly)
            {
                Namespace = type.Namespace,
                OpenGeneric = type.OpenGeneric,
                BaseTypes = type.BaseTypes,
                Interfaces = type.Interfaces,
                Attributes = [.. type.Attributes.Select(Attribute)],
                Constructors = type.Constructors?.Select(parameters => (IReadOnlyList<ConstructorParameter>)[.. parameters.Select(Parameter)]).ToList(),
            },
            StringComparer.Ordinal),
    };

    private static AttributeUse Attribute(AttributeData attribute) =>
        new(attribute.Type, [.. attribute.Arguments.Select(Constant)], attribute.Named.ToDictionary(named => named.Key, named => Constant(named.Value), StringComparer.Ordinal));

    private static TypedConstant Constant(Dotnet.Constant constant) => new(constant.Type, constant.Value?.DeepClone());

    private static ConstructorParameter Parameter(Dotnet.Parameter parameter) =>
        new(parameter.Name, checked((int)parameter.Position), parameter.Optional, parameter.Key, parameter.Type, parameter.Definition, parameter.Collection);
}

/// <summary>
/// One registration of the collection: its service type, lifetime and key, and what it binds the service to
/// (<see cref="Binding"/>): an implementation type the container constructs, an instance, or a factory.
/// </summary>
/// <param name="Service">The service type's ID.</param>
/// <param name="Lifetime"><c>Singleton</c>, <c>Scoped</c> or <c>Transient</c>, as the container names it.</param>
public sealed record Registration(string Service, string Lifetime)
{
    /// <summary>Whether it was registered with a key (<c>AddKeyedSingleton</c>), even <c>null</c>.</summary>
    public bool Keyed { get; init; }

    /// <summary>
    /// The key's identity: <see cref="DotnetDi.Unkeyed"/>, or a keyed registration's key
    /// (<c>System.Private.CoreLib:System.String:blue</c>), or null when the key has none that is stable across runs,
    /// such as an object compared by reference.
    /// </summary>
    public string? Key { get; init; } = DotnetDi.Unkeyed;

    /// <summary>How C# writes a keyed registration's key (<c>"blue"</c>, <c>42L</c>, <c>typeof(Gateway)</c>), when it has an identity.</summary>
    public string? KeyLabel { get; init; }

    /// <summary>The type of a key without an identity, by its ID.</summary>
    public string? KeyType { get; init; }

    /// <summary>
    /// What it binds its service to, when its key has an identity: <see cref="DotnetDi.TypeBinding"/>,
    /// <see cref="DotnetDi.InstanceBinding"/> or <see cref="DotnetDi.FactoryBinding"/>.
    /// </summary>
    public string? Binding { get; init; }

    /// <summary>A type binding's implementation type, or an instance binding's instance's type, by its ID.</summary>
    public string? Implementation { get; init; }

    /// <summary>A factory binding's factory, which is never invoked.</summary>
    public Factory? Factory { get; init; }

    /// <summary>The implementation type the container constructs for it, when it binds one (a type binding).</summary>
    public string? Constructed => Binding == DotnetDi.TypeBinding ? Implementation : null;

    /// <summary>How its service's key reads: <see cref="DotnetDi.Unkeyed"/>, or how C# writes its key.</summary>
    public string KeyShown => Keyed && KeyLabel is { } label ? label : Key ?? DotnetDi.Unkeyed;

    /// <summary>
    /// A registration of <paramref name="service"/> without a key that binds it to the implementation type
    /// <paramref name="implementation"/>, as an extension adds one.
    /// </summary>
    /// <param name="service">The service type's ID.</param>
    /// <param name="lifetime">Its lifetime, such as <c>Singleton</c>.</param>
    /// <param name="implementation">The implementation type's ID.</param>
    public static Registration OfType(string service, string lifetime, string implementation) =>
        new(service, lifetime) { Binding = DotnetDi.TypeBinding, Implementation = implementation };

    /// <summary>A registration of <paramref name="service"/> without a key that binds it to <paramref name="factory"/>, as an extension adds one.</summary>
    /// <param name="service">The service type's ID.</param>
    /// <param name="lifetime">Its lifetime, such as <c>Singleton</c>.</param>
    /// <param name="factory">The factory.</param>
    public static Registration OfFactory(string service, string lifetime, Factory factory) =>
        new(service, lifetime) { Binding = DotnetDi.FactoryBinding, Factory = factory };

    /// <summary>This registration with the key whose identity is <paramref name="id"/>, which reads as C# writes it, <paramref name="label"/>.</summary>
    /// <param name="id">The key's identity.</param>
    /// <param name="label">How C# writes it.</param>
    public Registration WithKey(string id, string label) => this with { Keyed = true, Key = id, KeyLabel = label };
}

/// <summary>
/// A factory binding's factory, named by its source, never by a name the compiler makes up: its identity
/// (<c>Fixture:Fixture.Composition::Services:lambda</c>) and how it reads (<c>lambda in Composition.Services</c>).
/// </summary>
/// <param name="Binds">Its identity.</param>
/// <param name="Shown">How it reads.</param>
public sealed record Factory(string Binds, string Shown);

/// <summary>
/// A type the collection names: how it reads, where it is declared, what it derives from and implements, the attributes
/// declared on it, and, for one the container constructs, its public constructors in declaration order.
/// </summary>
/// <param name="Label">As .NET writes it (<c>Fixture.Repository`1[T]</c>).</param>
/// <param name="Name">Its own name (<c>Repository`1</c>).</param>
/// <param name="Assembly">Its assembly's simple name.</param>
public sealed record DescribedType(string Label, string Name, string Assembly)
{
    /// <summary>Its namespace.</summary>
    public string? Namespace { get; init; }

    /// <summary>Whether it has unbound generic parameters, so the container constructs it only once closed.</summary>
    public bool OpenGeneric { get; init; }

    /// <summary>Its base types, nearest first, without <c>System.Object</c>, by their IDs.</summary>
    public IReadOnlyList<string> BaseTypes { get; init; } = [];

    /// <summary>The interfaces it implements, by their IDs, in ID order.</summary>
    public IReadOnlyList<string> Interfaces { get; init; } = [];

    /// <summary>The attributes declared on it.</summary>
    public IReadOnlyList<AttributeUse> Attributes { get; init; } = [];

    /// <summary>Its public constructors' parameters, in declaration order, for a type the container constructs; else null.</summary>
    public IReadOnlyList<IReadOnlyList<ConstructorParameter>>? Constructors { get; init; }

    /// <summary>
    /// Whether it implements the interface <paramref name="id"/>, or a closed type of the generic interface
    /// <paramref name="id"/> (<c>Acme:Acme.IHandler`1</c>).
    /// </summary>
    /// <param name="id">The interface's ID, or its generic type definition's.</param>
    public bool Implements(string id) => Interfaces.Any(@interface => @interface == id || Closes(@interface, id));

    /// <summary>The type arguments, as IDs, of each closed type of the generic interface <paramref name="id"/> it implements.</summary>
    /// <param name="id">The generic interface's ID (<c>Acme:Acme.IHandler`1</c>).</param>
    public IReadOnlyList<IReadOnlyList<string>> ArgumentsOf(string id) =>
    [
        .. Interfaces
            .Where(@interface => Closes(@interface, id) && @interface[^1] == DotnetDi.GenericClose)
            .Select(@interface => TypeArguments(@interface[(id.Length + 1)..^1])),
    ];

    /// <summary>The attribute of type <paramref name="id"/> declared on it, or null.</summary>
    /// <param name="id">The attribute type's ID.</param>
    public AttributeUse? Attribute(string id) => Attributes.FirstOrDefault(attribute => attribute.Type == id);

    /// <summary>Whether the type <paramref name="type"/> is a closed type of the generic type <paramref name="id"/>: its ID and its arguments.</summary>
    private static bool Closes(string type, string id) =>
        type.Length > id.Length && type.StartsWith(id, StringComparison.Ordinal) && type[id.Length] == DotnetDi.GenericOpen;

    /// <summary>The comma-separated type IDs of a closed generic type's arguments, each of which may have arguments of its own.</summary>
    private static List<string> TypeArguments(string list)
    {
        var arguments = new List<string>();
        var (depth, start) = (0, 0);
        for (var at = 0; at < list.Length; at++)
        {
            switch (list[at])
            {
                case DotnetDi.GenericOpen:
                    depth++;
                    break;
                case DotnetDi.GenericClose:
                    depth = Math.Max(0, depth - 1);
                    break;
                case DotnetDi.ArgumentSeparator when depth == 0:
                    arguments.Add(list[start..at]);
                    start = at + 1;
                    break;
                default:
                    break;
            }
        }

        arguments.Add(list[start..]);
        return arguments;
    }
}

/// <summary>An attribute declared on a type, as its data: reading it never ran its constructor.</summary>
/// <param name="Type">The attribute's type, by its ID.</param>
/// <param name="Arguments">Its constructor's arguments, in order.</param>
/// <param name="Named">Its named arguments, by name.</param>
public sealed record AttributeUse(string Type, IReadOnlyList<TypedConstant> Arguments, IReadOnlyDictionary<string, TypedConstant> Named);

/// <summary>A typed constant: an attribute argument as its declared type and its value, so a convention can match on either.</summary>
/// <param name="Type">The constant's type, by its ID (<c>System.Private.CoreLib:System.String</c>), as the argument declares it.</param>
/// <param name="Value">
/// Its value: a string, number or boolean as it is; an enum by its member's name (<c>Scoped</c>); a <c>System.Type</c>
/// by its ID; an array as its items, each a constant (<c>{"type", "value"}</c>, and decoded in <see cref="Items"/>); <c>NaN</c> and the infinities of a
/// floating-point type as .NET writes them (<c>NaN</c>, <c>Infinity</c>, <c>-Infinity</c>); null for null.
/// </param>
public sealed record TypedConstant(string Type, JsonNode? Value)
{
    /// <summary>
    /// An array's items, each a constant, in order, read from <see cref="Value"/>; null when it isn't an array.
    /// </summary>
    /// <exception cref="FormatException">An item isn't a constant (<c>{"type", "value"}</c>).</exception>
    public IReadOnlyList<TypedConstant>? Items => Value is JsonArray items ? [.. items.Select(Item)] : null;

    private TypedConstant Item(JsonNode? item) =>
        // Its value may be null, but it is there.
        item is JsonObject element && element["type"] is JsonValue type && type.TryGetValue<string>(out var name) && element.TryGetPropertyValue("value", out var value)
            ? new TypedConstant(name, value?.DeepClone())
            : throw new FormatException($"An item of a {Type} constant isn't a constant");

    /// <summary>Its value as a string, when it is one (a string, an enum's member name, a type's ID), else null.</summary>
    public string? Text => Value is JsonValue value && value.TryGetValue<string>(out var text) ? text : null;
}

/// <summary>A constructor parameter: what it asks the container for.</summary>
/// <param name="Name">Its name.</param>
/// <param name="Position">Its position, from 0.</param>
/// <param name="Optional">Whether it has a default value, so the container calls the constructor without it.</param>
/// <param name="Key">The key it asks for (<c>[FromKeyedServices]</c>): <see cref="DotnetDi.Unkeyed"/>, a key's identity, or null when it has none.</param>
/// <param name="Type">The type it asks for, by its ID: a sequence's element type for an <c>IEnumerable&lt;T&gt;</c>.</param>
/// <param name="Definition">The generic type definition of a closed generic <paramref name="Type"/>, which an open generic registration serves.</param>
/// <param name="Collection">Whether it is an <c>IEnumerable&lt;T&gt;</c>, which every registration of <c>T</c> serves.</param>
public sealed record ConstructorParameter(string? Name, int Position, bool Optional, string? Key, string Type, string? Definition, bool Collection);
