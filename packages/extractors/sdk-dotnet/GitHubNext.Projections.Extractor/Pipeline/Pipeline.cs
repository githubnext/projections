using System.Collections;
using System.Collections.Immutable;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// An ordered, immutable composition of named stages: a library's defaults, or an extension of them. Each operation
/// (<see cref="Before"/>, <see cref="After"/>, <see cref="Replace"/>, <see cref="Without"/>) returns a new composition
/// and leaves this one as it is. A composition is checked as it is composed: an operation that names a stage the
/// composition doesn't have, or that leaves it two stages with one name, throws an
/// <see cref="InvalidOperationException"/> saying so, so no stage runs in a composition that isn't what its author
/// meant.
/// </summary>
/// <typeparam name="TContext">The context the stages share in one run, which the library names.</typeparam>
public sealed class Pipeline<TContext> : IReadOnlyList<Stage<TContext>>
{
    private const string Separator = ", ";

    private readonly ImmutableArray<Stage<TContext>> _stages;

    /// <summary>A composition of <paramref name="stages"/>, in the order they run.</summary>
    /// <param name="stages">The stages, each with a name none of the others has.</param>
    /// <exception cref="InvalidOperationException">Two of the stages have one name.</exception>
    public Pipeline(params IEnumerable<Stage<TContext>> stages)
    {
        ArgumentNullException.ThrowIfNull(stages);
        _stages = [.. stages];
        foreach (var stage in _stages)
        {
            ArgumentNullException.ThrowIfNull(stage, nameof(stages));
        }

        Names = [.. _stages.Select(stage => stage.Name)];
        var seen = new HashSet<string>(StringComparer.Ordinal);
        foreach (var name in Names)
        {
            if (!seen.Add(name))
            {
                throw new InvalidOperationException(
                    Messages.Say(Messages.StageDuplicate, ("name", name), ("stages", string.Join(Separator, Names))));
            }
        }
    }

    /// <summary>The stages' names, in the order they run.</summary>
    public IReadOnlyList<string> Names { get; }

    /// <summary>How many stages the composition has.</summary>
    public int Count => _stages.Length;

    /// <summary>The stage at <paramref name="index"/>, in the order they run.</summary>
    /// <param name="index">The stage's position, from 0.</param>
    public Stage<TContext> this[int index] => _stages[index];

    /// <summary>This composition with <paramref name="stages"/> put before the stage named <paramref name="name"/>.</summary>
    /// <param name="name">The stage to run them before.</param>
    /// <param name="stages">The stages to add, in the order they run.</param>
    /// <exception cref="InvalidOperationException">
    /// The composition has no stage named <paramref name="name"/>, or would have two stages with one name.
    /// </exception>
    public Pipeline<TContext> Before(string name, params IEnumerable<Stage<TContext>> stages)
    {
        var at = IndexOf(name, "before");
        return new Pipeline<TContext>(_stages.InsertRange(at, stages));
    }

    /// <summary>This composition with <paramref name="stages"/> put after the stage named <paramref name="name"/>.</summary>
    /// <param name="name">The stage to run them after.</param>
    /// <param name="stages">The stages to add, in the order they run.</param>
    /// <exception cref="InvalidOperationException">
    /// The composition has no stage named <paramref name="name"/>, or would have two stages with one name.
    /// </exception>
    public Pipeline<TContext> After(string name, params IEnumerable<Stage<TContext>> stages)
    {
        var at = IndexOf(name, "after");
        return new Pipeline<TContext>(_stages.InsertRange(at + 1, stages));
    }

    /// <summary>This composition with <paramref name="stage"/> in place of the stage named <paramref name="name"/>.</summary>
    /// <param name="name">The stage to replace.</param>
    /// <param name="stage">The stage to run instead.</param>
    /// <exception cref="InvalidOperationException">
    /// The composition has no stage named <paramref name="name"/>, or would have two stages with one name.
    /// </exception>
    public Pipeline<TContext> Replace(string name, Stage<TContext> stage)
    {
        var at = IndexOf(name, "in place of");
        return new Pipeline<TContext>(_stages.SetItem(at, stage));
    }

    /// <summary>This composition without the stage named <paramref name="name"/>.</summary>
    /// <param name="name">The stage to remove.</param>
    /// <exception cref="InvalidOperationException">The composition has no stage named <paramref name="name"/>.</exception>
    public Pipeline<TContext> Without(string name)
    {
        var at = IndexOf(name, "without");
        return new Pipeline<TContext>(_stages.RemoveAt(at));
    }

    /// <summary>
    /// Runs each stage over <paramref name="context"/>, in order, waiting for each, and stops at the first that fails. On
    /// a context that is an <see cref="IRecordsFacts"/>, it records each stage's facts once the stage has run.
    /// </summary>
    /// <param name="context">The context the stages share.</param>
    /// <exception cref="StageFailedException">A stage failed; its exception is the inner exception.</exception>
    public void Run(TContext context)
    {
        foreach (var stage in _stages)
        {
            try
            {
                var running = stage.RunAsync(context);
                if (!running.IsCompletedSuccessfully)
                {
                    running.AsTask().GetAwaiter().GetResult();
                }
            }
            catch (Exception failure) when (failure is not OperationCanceledException)
            {
                throw new StageFailedException(stage.Name, failure);
            }

            Record(context, stage);
        }
    }

    /// <summary>
    /// Runs each stage over <paramref name="context"/>, in order, awaiting each, and stops at the first that fails. On
    /// a context that is an <see cref="IRecordsFacts"/>, it records each stage's facts once the stage has run.
    /// </summary>
    /// <param name="context">The context the stages share.</param>
    /// <param name="cancellationToken">Cancels the run; each stage that takes a token is given it.</param>
    /// <exception cref="StageFailedException">A stage failed; its exception is the inner exception.</exception>
    public async Task RunAsync(TContext context, CancellationToken cancellationToken = default)
    {
        foreach (var stage in _stages)
        {
            cancellationToken.ThrowIfCancellationRequested();
            try
            {
                await stage.RunAsync(context, cancellationToken).ConfigureAwait(false);
            }
            catch (Exception failure) when (failure is not OperationCanceledException)
            {
                throw new StageFailedException(stage.Name, failure);
            }

            Record(context, stage);
        }
    }

    /// <inheritdoc/>
    public IEnumerator<Stage<TContext>> GetEnumerator() => ((IEnumerable<Stage<TContext>>)_stages).GetEnumerator();

    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

    /// <inheritdoc/>
    public override string ToString() => string.Join(Separator, Names);

    private static void Record(TContext context, Stage<TContext> stage)
    {
        if (context is IRecordsFacts recording)
        {
            foreach (var fact in stage.Facts)
            {
                recording.Recorded.Add([.. fact]);
            }
        }
    }

    private int IndexOf(string name, string place)
    {
        ArgumentNullException.ThrowIfNull(name);
        for (var at = 0; at < _stages.Length; at++)
        {
            if (string.Equals(_stages[at].Name, name, StringComparison.Ordinal))
            {
                return at;
            }
        }

        throw new InvalidOperationException(
            Messages.Say(Messages.StageMissing, ("place", place), ("name", name), ("stages", string.Join(Separator, Names))));
    }
}
