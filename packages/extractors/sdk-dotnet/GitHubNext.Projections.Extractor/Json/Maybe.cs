using System.Text.Json;
using System.Text.Json.Serialization;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A field that may be absent, or present and possibly null: <c>default</c> when absent, so a property marked
/// <c>[JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingDefault)]</c> is left out, and present otherwise, written
/// as its value, null included. What is read is written back as it was.
/// </summary>
/// <typeparam name="T">The field's type.</typeparam>
[JsonConverter(typeof(MaybeConverterFactory))]
public readonly struct Maybe<T> : IEquatable<Maybe<T>>
{
    private readonly T _value;

    /// <summary>A present field holding <paramref name="value"/>, which may be null.</summary>
    public Maybe(T value)
    {
        _value = value;
        IsPresent = true;
    }

    /// <summary>Whether the field is present (its value may still be null).</summary>
    public bool IsPresent { get; }

    /// <summary>The field's value: <c>default</c> when it is absent.</summary>
    public T Value => _value;

    /// <summary>A present field holding <paramref name="value"/>.</summary>
    public static implicit operator Maybe<T>(T value) => new(value);

    /// <inheritdoc/>
    public bool Equals(Maybe<T> other) =>
        IsPresent == other.IsPresent && EqualityComparer<T>.Default.Equals(_value, other._value);

    /// <inheritdoc/>
    public override bool Equals(object? obj) => obj is Maybe<T> other && Equals(other);

    /// <inheritdoc/>
    public override int GetHashCode() => HashCode.Combine(IsPresent, _value);

    /// <summary>Whether two fields are both absent, or both present with equal values.</summary>
    public static bool operator ==(Maybe<T> left, Maybe<T> right) => left.Equals(right);

    /// <summary>Whether two fields differ in presence or value.</summary>
    public static bool operator !=(Maybe<T> left, Maybe<T> right) => !left.Equals(right);

    /// <inheritdoc/>
    public override string ToString() => IsPresent ? $"{_value}" : "(absent)";
}

/// <summary>Reads and writes <see cref="Maybe{T}"/>: a field that is read is present, null or not.</summary>
internal sealed class MaybeConverterFactory : JsonConverterFactory
{
    public override bool CanConvert(Type typeToConvert) =>
        typeToConvert.IsGenericType && typeToConvert.GetGenericTypeDefinition() == typeof(Maybe<>);

    public override JsonConverter CreateConverter(Type typeToConvert, JsonSerializerOptions options) =>
        (JsonConverter)Activator.CreateInstance(typeof(MaybeConverter<>).MakeGenericType(typeToConvert.GetGenericArguments()[0]))!;

    private sealed class MaybeConverter<T> : JsonConverter<Maybe<T>>
    {
        public override bool HandleNull => true;

        public override Maybe<T> Read(ref Utf8JsonReader reader, Type typeToConvert, JsonSerializerOptions options) =>
            new(JsonSerializer.Deserialize<T>(ref reader, options)!);

        public override void Write(Utf8JsonWriter writer, Maybe<T> value, JsonSerializerOptions options) =>
            JsonSerializer.Serialize(writer, value.Value, options);
    }
}
