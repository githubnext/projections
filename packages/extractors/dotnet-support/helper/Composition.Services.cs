using System.Collections;
using System.Globalization;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text.Encodings.Web;
using System.Text.Json;
using static Projections.Dotnet.Program;

namespace Projections.Dotnet;

/// <summary>The service composition graph (`dotnet-di`) of an IServiceCollection.</summary>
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

    /// <summary>`KeyedService.AnyKey` of the application's DI version, when it has keyed services.</summary>
    private static object? anyKey;

    private static readonly JsonSerializerOptions KeyJson = new() { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    /**
     * A key's identity, or null when it has none that is stable across runs. Beyond
     * scalars, a composite key is identified by every instance field, as a JSON
     * object so no value can be mistaken for a delimiter, but only when its type
     * compares by exactly those fields: a struct with the default equality, or a
     * record. A key compared by reference (or by custom equality) has no identity
     * that tells its instances apart the way the container does.
     */
    private static string? KeyId(object? key, int depth = 0)
    {
        if (key is null) return "null";
        if (anyKey is not null && ReferenceEquals(key, anyKey)) return "any-key";
        if (key is Type type) return "type:" + TypeId(type);
        if (key is string or bool or char or byte or sbyte or short or ushort or int or uint or long or ulong or float or double or decimal or Guid || key.GetType().IsEnum)
            return TypeId(key.GetType()) + ":" + Convert.ToString(key, CultureInfo.InvariantCulture);
        if (depth >= 4 || !ComparedByFields(key.GetType())) return null;
        var fields = new SortedDictionary<string, string>(StringComparer.Ordinal);
        for (var declaring = key.GetType(); declaring is not null && declaring != typeof(object) && declaring != typeof(ValueType); declaring = declaring.BaseType)
            foreach (var field in declaring.GetFields(BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.DeclaredOnly))
                if (KeyId(field.GetValue(key), depth + 1) is not { } part || !fields.TryAdd(FieldName(field), part)) return null;
        return TypeId(key.GetType()) + JsonSerializer.Serialize(fields, KeyJson);
    }

    /// <summary>
    /// Whether equal instances of `type` are exactly those with equal fields: a struct
    /// that keeps `ValueType.Equals`, or a record, whose compiler-generated equality
    /// compares every field. A record that writes its own typed `Equals` (or derives
    /// from one that does) keeps a compiler-generated `Equals(object)` that calls it,
    /// so the typed one is checked at every level too.
    /// </summary>
    private static bool ComparedByFields(Type type)
    {
        var equals = type.GetMethod(nameof(Equals), BindingFlags.Public | BindingFlags.Instance, [typeof(object)]);
        if (equals is null) return false;
        if (type.IsValueType && equals.DeclaringType == typeof(ValueType)) return true;
        if (equals.DeclaringType != type || !equals.IsDefined(typeof(CompilerGeneratedAttribute), false)) return false;
        for (var level = type; level is not null && level != typeof(object) && level != typeof(ValueType); level = level.BaseType)
        {
            var typed = level.GetMethod(nameof(Equals), BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly, [level]);
            if (typed is null || !typed.IsDefined(typeof(CompilerGeneratedAttribute), false)) return false;
        }
        return true;
    }

    /// <summary>A field's name, or its property's for an auto-property's backing field.</summary>
    private static string FieldName(FieldInfo field) =>
        field.Name.StartsWith('<') && field.Name.EndsWith(">k__BackingField", StringComparison.Ordinal)
            ? field.Name[1..^">k__BackingField".Length] : field.Name;

    /**
     * The container picks a constructor by resolvability, so inference has to use the
     * same rule rather than guessing: the greediest public constructor whose every
     * parameter is either registered or defaulted is the one that will actually run.
     */
    private static ConstructorInfo? SelectConstructor(Type implementation, Func<ParameterInfo, string?> resolve)
    {
        var constructors = implementation.GetConstructors(BindingFlags.Public | BindingFlags.Instance)
            .OrderByDescending(candidate => candidate.GetParameters().Length).ToArray();
        return constructors.FirstOrDefault(candidate =>
            candidate.GetParameters().All(parameter => parameter.HasDefaultValue || resolve(parameter) is not null));
    }

    private static string? ServiceKeyOf(ParameterInfo parameter)
    {
        var keyed = parameter.GetCustomAttributesData()
            .FirstOrDefault(attribute => attribute.AttributeType.FullName == Di + "FromKeyedServicesAttribute");
        if (keyed is null) return "unkeyed";
        var argument = keyed.ConstructorArguments.Count == 1 ? keyed.ConstructorArguments[0].Value : null;
        return KeyId(argument);
    }

    /**
     * A closed generic parameter is served by an open generic registration, and a
     * sequence parameter is served by every registration of its element type, so
     * both are followed to the service the container will actually resolve.
     */
    private static (string Service, bool Collection)? DependencyTarget(ParameterInfo parameter, HashSet<string> registered)
    {
        // A key without a stable identity matches no recorded service.
        if (ServiceKeyOf(parameter) is not { } key) return null;
        var type = parameter.ParameterType;
        var collection = type.IsGenericType && type.GetGenericTypeDefinition() == typeof(IEnumerable<>);
        var requested = collection ? type.GetGenericArguments()[0] : type;
        var candidates = requested.IsGenericType && !requested.IsGenericTypeDefinition
            ? new[] { requested, requested.GetGenericTypeDefinition() } : new[] { requested };
        foreach (var candidate in candidates)
        {
            var id = $"service:{TypeId(candidate)}:{key}";
            if (registered.Contains(id)) return (id, collection);
        }
        return null;
    }

    private static Graph DependencyInjection(IEnumerable services)
    {
        var graph = new Graph("architecture/v0");
        var ordinals = new Dictionary<string, int>();
        var constructed = new Dictionary<string, Type>();
        var registered = new HashSet<string>();
        var skipped = new SortedSet<string>(StringComparer.Ordinal);
        foreach (var descriptor in services)
        {
            var descriptorType = descriptor.GetType();
            object? Read(string name) => descriptorType.GetProperty(name, BindingFlags.Public | BindingFlags.Instance)?.GetValue(descriptor);
            anyKey ??= descriptorType.Assembly.GetType(Di + "KeyedService")?.GetProperty("AnyKey", BindingFlags.Public | BindingFlags.Static)?.GetValue(null);
            // Keyed services exist from Microsoft.Extensions.DependencyInjection 8; reading an
            // unkeyed accessor of a keyed descriptor throws, so only the matching set is read.
            var keyed = Read("IsKeyedService") is true;
            var serviceType = (Type)Read("ServiceType")!;
            var lifetime = Read("Lifetime")!.ToString();
            var serviceKey = keyed ? Read("ServiceKey") : null;
            if ((keyed ? KeyId(serviceKey) : "unkeyed") is not { } key)
            {
                skipped.Add($"{TypeId(serviceType)} keyed by {TypeId(serviceKey!.GetType())}");
                continue;
            }
            var service = $"service:{TypeId(serviceType)}:{key}";
            if (!ordinals.TryGetValue(service, out var ordinal))
                graph.Add(service, "service", serviceType.ToString(), new() { ["type"] = TypeId(serviceType), ["key"] = key });
            registered.Add(service);
            ordinals[service] = ordinal + 1;
            var registration = service + $":registration:{ordinal}";
            var implementationType = (Type?)Read(keyed ? "KeyedImplementationType" : "ImplementationType");
            var instance = Read(keyed ? "KeyedImplementationInstance" : "ImplementationInstance");
            var factory = (Delegate?)Read(keyed ? "KeyedImplementationFactory" : "ImplementationFactory");
            var data = new Dictionary<string, object?> { ["lifetime"] = lifetime, ["ordinal"] = ordinal, ["keyed"] = keyed };
            if (implementationType is not null) { data["registrationKind"] = "type"; data["implementation"] = TypeId(implementationType); }
            else if (instance is not null) { data["registrationKind"] = "instance"; data["implementation"] = TypeId(instance.GetType()); }
            else if (factory is not null)
            {
                data["registrationKind"] = "factory";
                var declaringType = factory.Method.DeclaringType;
                data["factory"] = $"{(declaringType is null ? "<dynamic>" : TypeId(declaringType))}::{factory.Method.Name}({string.Join(",", factory.Method.GetParameters().Select(p => TypeId(p.ParameterType)))})";
                data["factoryTargetType"] = factory.Target is null ? null : TypeId(factory.Target.GetType());
            }
            else throw new InvalidOperationException($"Unsupported service descriptor for {serviceType}");
            graph.Add(registration, "registration", $"{serviceType.Name} [{ordinal}]", data);
            graph.Link("registration", service, registration);
            var implementation = implementationType ?? instance?.GetType();
            if (implementation is not null)
            {
                var id = "implementation:" + TypeId(implementation);
                if (!graph.Entities.Any(node => node.Id == id)) graph.Add(id, "implementation", implementation.ToString(), new() { ["type"] = TypeId(implementation) });
                graph.Link("implements", registration, id);
                // Only a type registration is constructed by the container; an instance already exists.
                if (implementationType is not null && !implementationType.ContainsGenericParameters) constructed.TryAdd(id, implementationType);
            }
        }

        var unresolved = new SortedSet<string>(StringComparer.Ordinal);
        foreach (var (id, implementation) in constructed.OrderBy(entry => entry.Key, StringComparer.Ordinal))
        {
            var constructor = SelectConstructor(implementation, parameter => DependencyTarget(parameter, registered)?.Service);
            if (constructor is null) { unresolved.Add(TypeId(implementation)); continue; }
            foreach (var parameter in constructor.GetParameters())
            {
                if (DependencyTarget(parameter, registered) is not { } target) continue;
                graph.Link("dependsOn", id, target.Service, parameter.Name ?? parameter.Position.ToString(CultureInfo.InvariantCulture), new()
                {
                    ["parameter"] = parameter.Name,
                    ["position"] = parameter.Position,
                    ["collection"] = target.Collection,
                    ["optional"] = parameter.HasDefaultValue,
                }, "derived");
            }
        }

        graph.Metadata["limitations"] = new[]
        {
            "Factory registrations are recorded, not invoked. Instance state is not serialized. Registration ordinal is scoped to service type and key.",
            "Constructor dependencies are derived by applying the container's own constructor selection to type registrations; factory, instance and open generic registrations contribute no dependency edges.",
        };
        if (unresolved.Count > 0) graph.Metadata["unconstructableImplementations"] = unresolved.ToArray();
        if (skipped.Count > 0) graph.Metadata["unidentifiedKeyedRegistrations"] = skipped.ToArray();
        return graph;
    }
}
