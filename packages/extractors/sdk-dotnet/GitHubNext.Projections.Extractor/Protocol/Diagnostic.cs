using System.Globalization;
using System.Text.Json.Serialization;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A message about the examined revision, located where the extractor knows where: the file (relative to the project,
/// <c>/</c>-separated), the line and column (from 1) in it, and the tool's code for it (<c>TS2353</c>, <c>CS0246</c>).
/// A string is a diagnostic without a location.
/// </summary>
public sealed class Diagnostic
{
    /// <summary>What happened, in a sentence.</summary>
    [JsonPropertyName("message")]
    public required string Message { get; init; }

    /// <summary>The file it is about, relative to the project and <c>/</c>-separated.</summary>
    [JsonPropertyName("path")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Path { get; init; }

    /// <summary>The line in <see cref="Path"/>, from 1.</summary>
    [JsonPropertyName("line")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public long? Line { get; init; }

    /// <summary>The column on <see cref="Line"/>, from 1.</summary>
    [JsonPropertyName("column")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public long? Column { get; init; }

    /// <summary>The tool's code for it.</summary>
    [JsonPropertyName("code")]
    [JsonIgnore(Condition = JsonIgnoreCondition.WhenWritingNull)]
    public string? Code { get; init; }

    /// <summary>A diagnostic of <paramref name="message"/> alone.</summary>
    public static implicit operator Diagnostic(string message) => new() { Message = message };

    /// <summary>A diagnostic of <paramref name="message"/> alone.</summary>
    public static Diagnostic FromString(string message) => message;

    /// <summary>
    /// <c>src/app.ts:924 TS2353: Object literal …</c>: its location, its code and its message, as much of them as it has.
    /// </summary>
    public override string ToString()
    {
        var location = Location();
        if (location is not null && Code is not null)
        {
            return $"{location} {Code}: {Message}";
        }

        if (location is not null)
        {
            return $"{location}: {Message}";
        }

        return Code is null ? Message : $"{Code}: {Message}";
    }

    /// <summary>This diagnostic, checked as <paramref name="label"/> (<c>A warning</c>): a message, and positions from 1.</summary>
    internal Diagnostic Checked(string label)
    {
        if (string.IsNullOrWhiteSpace(Message))
        {
            throw new ArgumentException(Messages.Say(Messages.DiagnosticNeedsMessage, ("label", label), ("message", Words.Quoted(Message))));
        }

        CheckPosition(label, "line", Line);
        CheckPosition(label, "column", Column);
        return this;
    }

    private static void CheckPosition(string label, string field, long? value)
    {
        if (value is < 1)
        {
            throw new ArgumentException(Messages.Say(
                Messages.DiagnosticFieldNotPositive,
                ("label", label),
                ("field", field),
                ("value", value.Value.ToString(CultureInfo.InvariantCulture))));
        }
    }

    private string? Location()
    {
        if (Path is null)
        {
            return null;
        }

        if (Line is null)
        {
            return Path;
        }

        return Column is null ? $"{Path}:{Line}" : $"{Path}:{Line}:{Column}";
    }
}
