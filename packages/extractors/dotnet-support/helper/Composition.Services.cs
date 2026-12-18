using System.Collections;
using System.Reflection;
using static Projections.Dotnet.Program;

namespace Projections.Dotnet;

/// <summary>
/// The facts of an IServiceCollection (`dotnet-di`): each registration as the container holds it, with the stable
/// identities of its service, key and binding, and the facts of each type it names. The extractor's passes
/// (`packages/extractors/dotnet-services`) draw the service graph from them, so a team composes its own conventions on
/// top without reading the application again.
/// </summary>
internal static partial class Composition
{
    private static string TypeId(Type type)
    {
        if (type.IsGenericParameter) return $"!{type.GenericParameterPosition}";
        if (type.HasElementType) return TypeId(type.GetElementType()!) + (type.IsArray ? $"[{new string(',', type.GetArrayRank() - 1)}]" : type.IsByRef ? "&" : "*");
        var definition = type.IsGenericType ? type.GetGenericTypeDefinition() : type;
        var id = $"{definition.Assembly.GetName().Name}:{definition.FullName}";
        return type.IsGenericType && !type.IsGenericTypeDefinition ? id + "[" + string.Join(",", type.GetGenericArguments().Select(TypeId)) + "]" : id;
    }

    /// <summary>The key a parameter asks the container for: `unkeyed`, a key's identity, or null when it has none.</summary>
    private static string? ServiceKeyOf(ParameterInfo parameter)
    {
        var keyed = parameter.GetCustomAttributesData()
            .FirstOrDefault(attribute => attribute.AttributeType.FullName == Di + "FromKeyedServicesAttribute");
        if (keyed is null) return Constants.Unkeyed;
        var argument = keyed.ConstructorArguments.Count == 1 ? keyed.ConstructorArguments[0].Value : null;
        return KeyId(argument);
    }

    /**
     * What a constructor parameter asks the container for. A sequence parameter is served by every registration of
     * its element type, and a closed generic one by an open generic registration too, so both are named: the
     * extractor follows them to the service the container will actually resolve.
     */
    private static ParameterFacts Parameter(ParameterInfo parameter)
    {
        var type = parameter.ParameterType;
        var collection = type.IsGenericType && type.GetGenericTypeDefinition() == typeof(IEnumerable<>);
        var requested = collection ? type.GetGenericArguments()[0] : type;
        var definition = requested.IsGenericType && !requested.IsGenericTypeDefinition ? TypeId(requested.GetGenericTypeDefinition()) : null;
        return new(parameter.Name, parameter.Position, parameter.HasDefaultValue, ServiceKeyOf(parameter), TypeId(requested), definition, collection);
    }

    /// <summary>The facts of `type`, which conventions read: its names, where it is declared, what it derives from and implements, and its attributes.</summary>
    private static TypeFacts Describe(Type type)
    {
        var bases = new List<string>();
        for (var current = type.BaseType; current is not null && current != typeof(object); current = current.BaseType) bases.Add(TypeId(current));
        var interfaces = type.GetInterfaces().Select(TypeId).Order(StringComparer.Ordinal).ToArray();
        return new(type.ToString(), type.Name, type.Namespace, type.Assembly.GetName().Name ?? "", type.ContainsGenericParameters, [.. bases], interfaces, Attributes(type));
    }

    /// <summary>
    /// The attributes declared on `member` (a type, or a property or field), as their data: reading them never runs an
    /// attribute's constructor. An attribute whose type can't be loaded is one the application can't read either, so it
    /// is left out.
    /// </summary>
    private static AttributeFacts[] Attributes(MemberInfo member)
    {
        try
        {
            return [.. member.GetCustomAttributesData().Select(attribute => new AttributeFacts(
                TypeId(attribute.AttributeType),
                [.. attribute.ConstructorArguments.Select(AttributeValue)],
                new SortedDictionary<string, object?>(
                    attribute.NamedArguments.ToDictionary(argument => argument.MemberName, argument => AttributeValue(argument.TypedValue)),
                    StringComparer.Ordinal)))];
        }
        catch (Exception error) when (error is FileNotFoundException or FileLoadException or TypeLoadException)
        {
            // The application's own reflection fails on them the same way, so no convention can be read from them.
            Console.Error.WriteLine($"Left out the attributes of {member}, which can't be loaded: {error.Message}");
            return [];
        }
    }

    /// <summary>
    /// An attribute argument as JSON: a scalar as it is, an enum by its members' names, a type by its ID, an array by its
    /// items, and a number JSON can't write (`double.NaN`, `float.PositiveInfinity`) as C# writes it.
    /// </summary>
    private static object? AttributeValue(CustomAttributeTypedArgument argument) => argument.Value switch
    {
        null => null,
        Type type => TypeId(type),
        IReadOnlyCollection<CustomAttributeTypedArgument> items => items.Select(AttributeValue).ToArray(),
        var value when argument.ArgumentType.IsEnum => Enum.ToObject(argument.ArgumentType, value).ToString(),
        char character => character.ToString(),
        double value when !double.IsFinite(value) => "double." + NonFinite(value),
        float value when !float.IsFinite(value) => "float." + NonFinite(value),
        var value => value,
    };

    private static ServiceFacts Services(IEnumerable services)
    {
        var facts = new ServiceFacts();
        foreach (var descriptor in services)
        {
            var descriptorType = descriptor.GetType();
            object? Read(string name) => descriptorType.GetProperty(name, BindingFlags.Public | BindingFlags.Instance)?.GetValue(descriptor);
            anyKey ??= descriptorType.Assembly.GetType(Di + "KeyedService")?.GetProperty("AnyKey", BindingFlags.Public | BindingFlags.Static)?.GetValue(null);
            // Keyed services exist from Microsoft.Extensions.DependencyInjection 8; reading an
            // unkeyed accessor of a keyed descriptor throws, so only the matching set is read.
            var keyed = Read("IsKeyedService") is true;
            var serviceType = (Type)Read("ServiceType")!;
            var lifetime = Read("Lifetime")!.ToString()!;
            var serviceKey = keyed ? Read("ServiceKey") : null;
            var registration = new RegistrationFacts(TypeId(serviceType), lifetime) { Keyed = keyed };
            if (keyed)
            {
                registration.Key = KeyId(serviceKey);
                if (registration.Key is null) registration.KeyType = TypeId(serviceKey!.GetType());
                else registration.KeyLabel = KeyLabel(serviceKey);
            }
            facts.Registrations.Add(registration);
            if (registration.Key is null) continue;
            facts.Describe(registration.Service, serviceType, Describe);
            var implementationType = (Type?)Read(keyed ? "KeyedImplementationType" : "ImplementationType");
            var instance = Read(keyed ? "KeyedImplementationInstance" : "ImplementationInstance");
            var factory = (Delegate?)Read(keyed ? "KeyedImplementationFactory" : "ImplementationFactory");
            var implementation = implementationType ?? instance?.GetType();
            if (implementationType is not null) registration.Kind = Constants.TypeRegistration;
            else if (instance is not null) registration.Kind = Constants.InstanceRegistration;
            else if (factory is not null)
            {
                registration.Kind = Constants.FactoryRegistration;
                var (binds, shown) = FactoryBinding(factory.Method);
                registration.Factory = new(binds, shown);
            }
            else throw new InvalidOperationException($"Unsupported service descriptor for {serviceType}");
            if (implementation is null) continue;
            registration.Implementation = TypeId(implementation);
            var described = facts.Describe(registration.Implementation, implementation, Describe);
            // Only a closed type registration is constructed by the container; an instance already exists.
            if (implementationType is not null && !implementationType.ContainsGenericParameters && described.Constructors is null)
            {
                described.Constructors = [.. implementationType.GetConstructors(BindingFlags.Public | BindingFlags.Instance)
                    .Select(constructor => constructor.GetParameters().Select(Parameter).ToArray())];
            }
        }
        return facts;
    }
}

/// <summary>The facts of a service collection: its registrations, in order, and the types they name, by ID.</summary>
internal sealed class ServiceFacts
{
    public List<RegistrationFacts> Registrations { get; } = [];
    public SortedDictionary<string, TypeFacts> Types { get; } = new(StringComparer.Ordinal);

    /// <summary>The facts of `type`, whose ID is `id`, described once.</summary>
    public TypeFacts Describe(string id, Type type, Func<Type, TypeFacts> describe)
    {
        if (!Types.TryGetValue(id, out var facts)) Types[id] = facts = describe(type);
        return facts;
    }
}

/// <summary>
/// One registration: its service type, its key's identity (`unkeyed`, or null with its type when it has none that is
/// stable) and how C# writes it, its lifetime, and what it binds the service to: an implementation type, an instance
/// of a type, or a factory, by the identity and name its source gives it.
/// </summary>
internal sealed record RegistrationFacts(string Service, string Lifetime)
{
    public bool Keyed { get; init; }
    public string? Key { get; set; } = Constants.Unkeyed;
    public string? KeyLabel { get; set; }
    public string? KeyType { get; set; }
    public string? Kind { get; set; }
    public string? Implementation { get; set; }
    public FactoryFacts? Factory { get; set; }
}

internal sealed record FactoryFacts(string Binds, string Shown);

/// <summary>A type: how it reads, where it is declared, what it derives from and implements, its attributes, and, for one the container constructs, its public constructors.</summary>
internal sealed record TypeFacts(string Label, string Name, string? Namespace, string Assembly, bool OpenGeneric, string[] BaseTypes, string[] Interfaces, AttributeFacts[] Attributes)
{
    public ParameterFacts[][]? Constructors { get; set; }
}

internal sealed record AttributeFacts(string Type, object?[] Arguments, SortedDictionary<string, object?> Named);

internal sealed record ParameterFacts(string? Name, int Position, bool Optional, string? Key, string Type, string? Definition, bool Collection);
