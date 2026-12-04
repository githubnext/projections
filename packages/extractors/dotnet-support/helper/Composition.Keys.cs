using System.Globalization;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text.Encodings.Web;
using System.Text.Json;

namespace Projections.Dotnet;

/// <summary>The stable identities of `dotnet-di` service keys.</summary>
internal static partial class Composition
{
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
}
