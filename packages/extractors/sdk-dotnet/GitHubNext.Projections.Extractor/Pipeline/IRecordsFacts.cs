namespace GitHubNext.Projections.Extractor;

/// <summary>
/// A context that records the facts of the stages that ran (docs/contracts/fluency.md): once a stage runs without
/// failing, <see cref="Pipeline{TContext}"/> adds its <see cref="Stage{TContext}.Facts"/> to <see cref="Recorded"/>.
/// </summary>
public interface IRecordsFacts
{
    /// <summary>
    /// The facts the stages that ran record, in the order they ran, each a path of keys under an item's <c>data</c>:
    /// what <see cref="Fluency.State"/> takes to state the extraction's <c>fluency</c> and <c>unrecorded</c>.
    /// </summary>
    public IList<IReadOnlyList<string>> Recorded { get; }
}
