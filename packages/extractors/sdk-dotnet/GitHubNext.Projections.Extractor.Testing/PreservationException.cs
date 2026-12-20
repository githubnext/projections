namespace GitHubNext.Projections.Extractor.Testing;

/// <summary>
/// An extension doesn't preserve its built-in (see <see cref="Preservation"/>): it lost or changed a built-in item,
/// changed the schema, drew another extraction when run again, or drew one that isn't well formed.
/// </summary>
public sealed class PreservationException : Exception
{
    /// <summary>An extension doesn't preserve its built-in.</summary>
    public PreservationException()
    {
    }

    /// <summary>An extension doesn't preserve its built-in, as <paramref name="message"/> says.</summary>
    /// <param name="message">What it lost, changed or drew.</param>
    public PreservationException(string message)
        : base(message)
    {
    }

    /// <summary>An extension doesn't preserve its built-in, as <paramref name="message"/> says.</summary>
    /// <param name="message">What it lost, changed or drew.</param>
    /// <param name="innerException">The failure behind it.</param>
    public PreservationException(string message, Exception innerException)
        : base(message, innerException)
    {
    }
}
