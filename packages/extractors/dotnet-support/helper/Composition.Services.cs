using System.Collections;
using System.Globalization;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using Projections.Dotnet.Facts;
using static Projections.Dotnet.Program;

namespace Projections.Dotnet;

/// <summary>
/// The facts of an IServiceCollection (`dotnet-di`): each registration as the container holds it (`di.registration`),
/// with the stable identities of its service, key and binding, and the facts of each type it names (`di.type`). The
/// DotnetServices library's stages draw the service graph from them, so a team composes its own conventions on top
/// without reading the application again.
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
    private static Facts.Parameter Parameter(ParameterInfo parameter)
    {
        var type = parameter.ParameterType;
        var collection = type.IsGenericType && type.GetGenericTypeDefinition() == typeof(IEnumerable<>);
        var requested = collection ? type.GetGenericArguments()[0] : type;
        return new()
        {
            Name = parameter.Name,
            Position = parameter.Position,
            Optional = parameter.HasDefaultValue,
            Key = ServiceKeyOf(parameter),
            Type = TypeId(requested),
            Definition = requested.IsGenericType && !requested.IsGenericTypeDefinition ? TypeId(requested.GetGenericTypeDefinition()) : null,
            Collection = collection,
        };
    }

    /// <summary>
    /// The `di.type` fact of `type`, whose ID is `id`, which conventions read: its names, where it is declared, what it
    /// derives from and implements, its attributes, and `constructors`, for a type the container constructs.
    /// </summary>
    private static DiType Describe(string id, Type type, List<List<Facts.Parameter>>? constructors)
    {
        var bases = new List<string>();
        for (var current = type.BaseType; current is not null && current != typeof(object); current = current.BaseType) bases.Add(TypeId(current));
        return new()
        {
            Id = id,
            Label = type.ToString(),
            Name = type.Name,
            Namespace = type.Namespace,
            Assembly = type.Assembly.GetName().Name ?? "",
            OpenGeneric = type.ContainsGenericParameters,
            BaseTypes = bases,
            Interfaces = [.. type.GetInterfaces().Select(TypeId).Order(StringComparer.Ordinal)],
            Attributes = Attributes(type),
            Constructors = constructors,
        };
    }

    /// <summary>
    /// The attributes declared on `type`, as their data: reading them never runs an attribute's constructor. An
    /// attribute whose type can't be loaded is one the application can't read either, so it is left out.
    /// </summary>
    private static List<AttributeData> Attributes(Type type)
    {
        try
        {
            return [.. type.GetCustomAttributesData().Select(attribute => new AttributeData
            {
                Type = TypeId(attribute.AttributeType),
                Arguments = [.. attribute.ConstructorArguments.Select(Constant)],
                Named = attribute.NamedArguments
                    .OrderBy(argument => argument.MemberName, StringComparer.Ordinal)
                    .ToDictionary(argument => argument.MemberName, argument => Constant(argument.TypedValue), StringComparer.Ordinal),
            })];
        }
        catch (Exception error) when (error is FileNotFoundException or FileLoadException or TypeLoadException)
        {
            // The application's own reflection fails on them the same way, so no convention can be read from them.
            Console.Error.WriteLine($"Left out the attributes of {type}, which can't be loaded: {error.Message}");
            return [];
        }
    }

    /// <summary>
    /// An attribute argument as a typed constant: its declared type's ID, and its value: a scalar as it is, an enum by
    /// its members' names, a type by its ID, an array by its items (each a constant), and a floating-point number JSON
    /// can't write as .NET writes it (`NaN`, `Infinity`, `-Infinity`).
    /// </summary>
    private static Constant Constant(CustomAttributeTypedArgument argument) => new()
    {
        Type = TypeId(argument.ArgumentType),
        Value = argument.Value switch
        {
            null => null,
            Type type => TypeId(type),
            IReadOnlyCollection<CustomAttributeTypedArgument> items => new JsonArray([.. items.Select(item => JsonSerializer.SerializeToNode(Constant(item)))]),
            var value when argument.ArgumentType.IsEnum => Enum.ToObject(argument.ArgumentType, value).ToString(),
            char character => character.ToString(),
            double value when !double.IsFinite(value) => value.ToString(CultureInfo.InvariantCulture),
            float value when !float.IsFinite(value) => value.ToString(CultureInfo.InvariantCulture),
            var value => JsonSerializer.SerializeToNode(value, value.GetType()),
        },
    };

    /// <summary>
    /// The `di.registration` facts of a service collection, each identified by its place in it (`registration:3`), and
    /// the `di.type` fact of each type they name, the public constructors of each closed type a type registration binds
    /// included.
    /// </summary>
    private static List<object> GatherServices(IEnumerable services)
    {
        var facts = new List<object>();
        var types = new SortedDictionary<string, (Type Type, List<List<Facts.Parameter>>? Constructors)>(StringComparer.Ordinal);
        void Name(string id, Type type) => types.TryAdd(id, (type, null));
        var index = 0;
        foreach (var descriptor in services)
        {
            var descriptorType = descriptor.GetType();
            object? Read(string name) => descriptorType.GetProperty(name, BindingFlags.Public | BindingFlags.Instance)?.GetValue(descriptor);
            anyKey ??= descriptorType.Assembly.GetType(Di + "KeyedService")?.GetProperty("AnyKey", BindingFlags.Public | BindingFlags.Static)?.GetValue(null);
            // Keyed services exist from Microsoft.Extensions.DependencyInjection 8; reading an
            // unkeyed accessor of a keyed descriptor throws, so only the matching set is read.
            var keyed = Read("IsKeyedService") is true;
            var serviceType = (Type)Read("ServiceType")!;
            var serviceKey = keyed ? Read("ServiceKey") : null;
            var key = keyed ? KeyId(serviceKey) : Constants.Unkeyed;
            var at = index++;
            DiRegistration Registration(string? binding = null, string? implementation = null, Facts.Factory? factory = null) => new()
            {
                Id = $"{Constants.RegistrationFact}{at}",
                Index = at,
                Service = TypeId(serviceType),
                Lifetime = Read("Lifetime")!.ToString()!,
                Keyed = keyed,
                Key = key,
                KeyLabel = keyed && key is not null ? KeyLabel(serviceKey) : null,
                KeyType = key is null ? TypeId(serviceKey!.GetType()) : null,
                Binding = binding,
                Implementation = implementation,
                Factory = factory,
            };
            // Its service is described even when its key has no stable identity, so an extension can read the type.
            Name(TypeId(serviceType), serviceType);
            if (key is null)
            {
                facts.Add(Registration());
                continue;
            }
            var implementationType = (Type?)Read(keyed ? "KeyedImplementationType" : "ImplementationType");
            var instance = Read(keyed ? "KeyedImplementationInstance" : "ImplementationInstance");
            var factory = (Delegate?)Read(keyed ? "KeyedImplementationFactory" : "ImplementationFactory");
            if (implementationType is null && instance is null)
            {
                if (factory is null) throw new InvalidOperationException($"Unsupported service descriptor for {serviceType}");
                var (binds, shown) = FactoryBinding(factory.Method);
                facts.Add(Registration(Constants.FactoryRegistration, factory: new() { Binds = binds, Shown = shown }));
                continue;
            }
            var implementation = implementationType ?? instance!.GetType();
            var implementationId = TypeId(implementation);
            facts.Add(Registration(implementationType is null ? Constants.InstanceRegistration : Constants.TypeRegistration, implementationId));
            Name(implementationId, implementation);
            // Only a closed type registration is constructed by the container; an instance already exists.
            if (implementationType is not null && !implementationType.ContainsGenericParameters && types[implementationId].Constructors is null)
            {
                types[implementationId] = (implementation, [.. implementationType.GetConstructors(BindingFlags.Public | BindingFlags.Instance)
                    .Select(constructor => constructor.GetParameters().Select(Parameter).ToList())]);
            }
        }
        facts.AddRange(types.Select(type => Describe(type.Key, type.Value.Type, type.Value.Constructors)));
        return facts;
    }
}
