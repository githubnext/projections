namespace GitHubNext.Projections.Extractor.Testing;

/// <summary>
/// What <see cref="Preservation"/> found when an extension preserved its built-in: both extractions, normalized (each
/// item list in order of ID), and the IDs of the items the extension adds, for the extension's own assertions.
/// </summary>
public sealed class Composition
{
    internal Composition(Extraction builtIn, Extraction extraction, IReadOnlyList<string> added)
    {
        BuiltIn = builtIn;
        Extraction = extraction;
        Added = added;
    }

    /// <summary>The built-in's extraction, normalized.</summary>
    public Extraction BuiltIn { get; }

    /// <summary>The extension's extraction, normalized.</summary>
    public Extraction Extraction { get; }

    /// <summary>The IDs of the entities and relationships the extension adds, in order (ordinal).</summary>
    public IReadOnlyList<string> Added { get; }
}
