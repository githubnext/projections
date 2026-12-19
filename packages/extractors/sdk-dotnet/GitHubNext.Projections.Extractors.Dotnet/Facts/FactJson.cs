using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.Json.Serialization.Metadata;
using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// How facts are read: a field set to null fails unless its schema allows null, which a typed class can't say once
/// read, since an optional field it leaves out reads as null too. A field allows null when it is required and nullable,
/// a <see cref="Maybe{T}"/> (absent or null), or any JSON value (a <see cref="JsonNode"/> or <see cref="JsonElement"/>;
/// a <see cref="JsonObject"/> or <see cref="JsonArray"/> is an object or an array, never null).
/// </summary>
internal static class FactJson
{
    internal static JsonSerializerOptions Options { get; } = new()
    {
        TypeInfoResolver = new DefaultJsonTypeInfoResolver { Modifiers = { RejectNulls } },
    };

    private static void RejectNulls(JsonTypeInfo type)
    {
        if (type.Kind != JsonTypeInfoKind.Object)
        {
            return;
        }

        foreach (var property in type.Properties)
        {
            if (property.Set is not { } set || AllowsNull(property))
            {
                continue;
            }

            var name = property.Name;
            property.Set = (target, value) =>
            {
                if (value is null)
                {
                    throw new JsonException($"{name} is null, which its schema doesn't allow");
                }

                set(target, value);
            };
        }
    }

    private static bool AllowsNull(JsonPropertyInfo property) =>
        property.IsExtensionData
        || (property.IsRequired && property.IsSetNullable)
        || (property.PropertyType.IsGenericType && property.PropertyType.GetGenericTypeDefinition() == typeof(Maybe<>))
        || property.PropertyType == typeof(JsonElement)
        || property.PropertyType == typeof(JsonElement?)
        || property.PropertyType == typeof(JsonNode);
}
