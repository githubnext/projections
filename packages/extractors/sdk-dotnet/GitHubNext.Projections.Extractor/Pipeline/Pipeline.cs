using System.Collections;
using System.Collections.Immutable;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// An ordered, immutable composition of named stages: a library's defaults, or an extension of them. Each operation
/// (<see cref="Before"/>, <see cref="After"/>, <see cref="Replace"/>, <see cref="Without"/>) returns a new composition
/// and leaves this one as it is. A composition is checked as it is composed: an operation that names a stage the
/// composition doesn't have, or that leaves it two stages with one name, throws an
/// <see cref="InvalidOperationException"/> saying so, so no stage runs in a composition that isn't what its author
/// meant. Its stages may need and give <see cref="Guarantee{TContext}"/>s (decision 0231): a replacement that drops one
/// the stage it replaces gave throws as it is composed, and <see cref="Check"/>, which a run calls before any stage runs,
/// throws when a stage needs one no stage before it gives.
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
        ThrowIfDuplicate(Names);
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

    /// <summary>
    /// This composition with <paramref name="stage"/> in place of the stage named <paramref name="name"/>. A guarantee
    /// <paramref name="stage"/> gives without a check keeps every check the replaced stage declared of it, each of which
    /// must hold.
    /// </summary>
    /// <param name="name">The stage to replace.</param>
    /// <param name="stage">The stage to run instead, which gives each guarantee the replaced stage gave.</param>
    /// <exception cref="InvalidOperationException">
    /// The composition has no stage named <paramref name="name"/>, would have two stages with one name, or
    /// <paramref name="stage"/> doesn't give a guarantee the stage it replaces gave, checked in that order.
    /// </exception>
    public Pipeline<TContext> Replace(string name, Stage<TContext> stage)
    {
        var at = IndexOf(name, "in place of");
        ArgumentNullException.ThrowIfNull(stage);
        // A name failure comes before a guarantee the replacement drops.
        ThrowIfDuplicate([.. _stages.SetItem(at, stage).Select(each => each.Name)]);
        return new Pipeline<TContext>(_stages.SetItem(at, stage.Keeping(_stages[at])));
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
    /// Throws, with the SDK contract's words, when a stage needs a guarantee no stage before it gives: the first such
    /// need, in the order the stages run, naming the first stage after it that gives it, if one does. A run checks it
    /// before any stage runs.
    /// </summary>
    /// <exception cref="InvalidOperationException">A stage needs a guarantee no stage before it gives.</exception>
    public void Check()
    {
        for (var at = 0; at < _stages.Length; at++)
        {
            var stage = _stages[at];
            foreach (var need in stage.Needed)
            {
                if (_stages.Take(at).Any(earlier => earlier.GivesValue(need)))
                {
                    continue;
                }

                var giver = _stages.Skip(at + 1).FirstOrDefault(later => later.GivesValue(need));
                throw new InvalidOperationException(Unmet(stage, need, giver));
            }
        }
    }

    /// <summary>
    /// Checks the composition (<see cref="Check"/>), then runs each stage over <paramref name="context"/>, in order,
    /// waiting for each, and stops at the first that fails. Once a stage has run, the check of each guarantee it gives
    /// that carries one runs.
    /// </summary>
    /// <param name="context">The context the stages share.</param>
    /// <exception cref="InvalidOperationException">
    /// A stage needs a guarantee no stage before it gives, or a guarantee a stage gives doesn't hold once it has run.
    /// </exception>
    /// <exception cref="StageFailedException">A stage failed; its exception is the inner exception.</exception>
    public void Run(TContext context)
    {
        Check();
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

            stage.Gave(context);
        }
    }

    /// <summary>
    /// Checks the composition (<see cref="Check"/>), then runs each stage over <paramref name="context"/>, in order,
    /// awaiting each, and stops at the first that fails. Once a stage has run, the check of each guarantee it gives that
    /// carries one runs.
    /// </summary>
    /// <param name="context">The context the stages share.</param>
    /// <param name="cancellationToken">Cancels the run; each stage that takes a token is given it.</param>
    /// <exception cref="InvalidOperationException">
    /// A stage needs a guarantee no stage before it gives, or a guarantee a stage gives doesn't hold once it has run.
    /// </exception>
    /// <exception cref="StageFailedException">A stage failed; its exception is the inner exception.</exception>
    public async Task RunAsync(TContext context, CancellationToken cancellationToken = default)
    {
        Check();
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

            stage.Gave(context);
        }
    }

    /// <inheritdoc/>
    public IEnumerator<Stage<TContext>> GetEnumerator() => ((IEnumerable<Stage<TContext>>)_stages).GetEnumerator();

    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

    /// <inheritdoc/>
    public override string ToString() => string.Join(Separator, Names);

    /// <summary>
    /// The SDK contract's words for <paramref name="stage"/>'s <paramref name="need"/>, which no stage before it gives,
    /// and <paramref name="giver"/>, the first after it that does, if one does.
    /// </summary>
    private static string Unmet(Stage<TContext> stage, string need, Stage<TContext>? giver)
    {
        if (giver is null)
        {
            return Messages.Say(Messages.GuaranteeNotGiven, ("stage", stage.Name), ("guarantee", need));
        }

        return Messages.Say(Messages.GuaranteeGivenLater, ("stage", stage.Name), ("guarantee", need), ("giver", giver.Name));
    }

    /// <summary>Throws, with the SDK contract's words, when two of <paramref name="names"/> are one name.</summary>
    private static void ThrowIfDuplicate(IReadOnlyList<string> names)
    {
        var seen = new HashSet<string>(StringComparer.Ordinal);
        foreach (var name in names)
        {
            if (!seen.Add(name))
            {
                throw new InvalidOperationException(
                    Messages.Say(Messages.StageDuplicate, ("name", name), ("stages", string.Join(Separator, names))));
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
