using System.Collections.Immutable;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// One named step of a composition (<see cref="Pipeline{TContext}"/>): it reads and adds to the context a run shares, such
/// as the facts a library loaded and the <see cref="Graph"/> it draws. Its name is a stable extension point: an
/// extension puts its own stages before or after it, replaces it or removes it by name. It may say what it promises the
/// stages after it (<see cref="Gives"/>) and what it requires of those before it (<see cref="Needs"/>), as
/// <see cref="Guarantee{TContext}"/>s the composition enforces.
/// </summary>
/// <typeparam name="TContext">The context the composition's stages share in one run, which the library names.</typeparam>
public sealed class Stage<TContext>
{
    private readonly Func<TContext, CancellationToken, ValueTask> _run;
    private readonly ImmutableArray<Guarantee<TContext>> _gives;
    private readonly ImmutableArray<string> _needs;

    /// <summary>A stage named <paramref name="name"/> that runs <paramref name="run"/> over the context.</summary>
    /// <param name="name">The stage's name, unique in its composition.</param>
    /// <param name="run">What the stage does; an exception fails the run.</param>
    public Stage(string name, Action<TContext> run)
        : this(name, Synchronous(run))
    {
    }

    /// <summary>A stage named <paramref name="name"/> that runs <paramref name="run"/>, asynchronously, over the context.</summary>
    /// <param name="name">The stage's name, unique in its composition.</param>
    /// <param name="run">What the stage does; an exception fails the run.</param>
    public Stage(string name, Func<TContext, Task> run)
        : this(name, Asynchronous(run))
    {
    }

    /// <summary>
    /// A stage named <paramref name="name"/> that runs <paramref name="run"/>, asynchronously, over the context, with the
    /// run's cancellation token.
    /// </summary>
    /// <param name="name">The stage's name, unique in its composition.</param>
    /// <param name="run">What the stage does; an exception fails the run.</param>
    public Stage(string name, Func<TContext, CancellationToken, Task> run)
        : this(name, Asynchronous(run))
    {
    }

    private Stage(string name, Func<TContext, CancellationToken, ValueTask> run)
        : this(name, run, [], [])
    {
    }

    private Stage(
        string name,
        Func<TContext, CancellationToken, ValueTask> run,
        ImmutableArray<Guarantee<TContext>> gives,
        ImmutableArray<string> needs)
    {
        ArgumentException.ThrowIfNullOrEmpty(name);
        Name = name;
        _run = run;
        _gives = gives;
        _needs = needs;
    }

    /// <summary>The stage's name, unique in its composition.</summary>
    public string Name { get; }

    /// <summary>The values of the guarantees it gives the stages after it, in the order it declares them.</summary>
    public IReadOnlyList<string> Given => [.. _gives.Select(given => given.Value)];

    /// <summary>The values of the guarantees it needs a stage before it to give, in the order it declares them.</summary>
    public IReadOnlyList<string> Needed => _needs;

    /// <summary>
    /// This stage, giving <paramref name="guarantees"/> to the stages after it: once it has run, the check of each that
    /// carries one runs, and the run fails when it finds the promise doesn't hold.
    /// </summary>
    /// <param name="guarantees">What it promises the stages after it.</param>
    public Stage<TContext> Gives(params IEnumerable<Guarantee<TContext>> guarantees)
    {
        ArgumentNullException.ThrowIfNull(guarantees);
        ImmutableArray<Guarantee<TContext>> added = [.. guarantees];
        foreach (var guarantee in added)
        {
            ArgumentNullException.ThrowIfNull(guarantee, nameof(guarantees));
        }

        return new Stage<TContext>(Name, _run, _gives.AddRange(added), _needs);
    }

    /// <summary>This stage, needing a stage before it to give <paramref name="guarantees"/>.</summary>
    /// <param name="guarantees">What it requires of the stages before it.</param>
    public Stage<TContext> Needs(params IEnumerable<Guarantee<TContext>> guarantees)
    {
        ArgumentNullException.ThrowIfNull(guarantees);
        ImmutableArray<Guarantee<TContext>> added = [.. guarantees];
        foreach (var guarantee in added)
        {
            ArgumentNullException.ThrowIfNull(guarantee, nameof(guarantees));
        }

        return new Stage<TContext>(Name, _run, _gives, _needs.AddRange(added.Select(guarantee => guarantee.Value)));
    }

    /// <summary>Runs the stage over <paramref name="context"/>, alone: a composition runs its stages in order.</summary>
    /// <param name="context">The context the run shares.</param>
    /// <param name="cancellationToken">Cancels the run.</param>
    public ValueTask RunAsync(TContext context, CancellationToken cancellationToken = default) => _run(context, cancellationToken);

    /// <summary>
    /// What a composition does once this stage has run over <paramref name="context"/>: runs the check of each
    /// guarantee it gives that carries one. <see cref="Pipeline{TContext}.Run"/> calls it after each stage; a library
    /// that runs its stages itself calls it after each, once its <see cref="RunAsync"/> has succeeded.
    /// </summary>
    /// <param name="context">The context the stage ran over.</param>
    /// <exception cref="InvalidOperationException">
    /// A guarantee it gives doesn't hold; the message is the SDK contract's, naming the stage and the guarantee.
    /// </exception>
    public void Gave(TContext context)
    {
        foreach (var given in _gives)
        {
            if (!given.Holds(context))
            {
                throw new InvalidOperationException(
                    Messages.Say(Messages.GuaranteeBroken, ("stage", Name), ("guarantee", given.Value)));
            }
        }
    }

    /// <summary>Whether it gives the guarantee whose value is <paramref name="value"/>.</summary>
    internal bool GivesValue(string value) => _gives.Any(given => string.Equals(given.Value, value, StringComparison.Ordinal));

    /// <summary>
    /// This stage, in place of <paramref name="replaced"/>: each guarantee it gives without a check keeps every check
    /// <paramref name="replaced"/> declares of it, all of which must hold, so a wrapper that skips the stage it wraps is
    /// still found out.
    /// </summary>
    /// <exception cref="InvalidOperationException">It doesn't give a guarantee <paramref name="replaced"/> gave.</exception>
    internal Stage<TContext> Keeping(Stage<TContext> replaced)
    {
        foreach (var given in replaced._gives)
        {
            if (!GivesValue(given.Value))
            {
                throw new InvalidOperationException(Messages.Say(
                    Messages.GuaranteeDropped, ("stage", Name), ("replaced", replaced.Name), ("guarantee", given.Value)));
            }
        }

        return new Stage<TContext>(Name, _run, [.. _gives.Select(given => given.Keeping(replaced._gives))], _needs);
    }

    /// <inheritdoc/>
    public override string ToString() => Name;

    private static Func<TContext, CancellationToken, ValueTask> Synchronous(Action<TContext> run)
    {
        ArgumentNullException.ThrowIfNull(run);
        return (context, _) =>
        {
            run(context);
            return ValueTask.CompletedTask;
        };
    }

    private static Func<TContext, CancellationToken, ValueTask> Asynchronous(Func<TContext, Task> run)
    {
        ArgumentNullException.ThrowIfNull(run);
        return (context, _) => new ValueTask(run(context));
    }

    private static Func<TContext, CancellationToken, ValueTask> Asynchronous(Func<TContext, CancellationToken, Task> run)
    {
        ArgumentNullException.ThrowIfNull(run);
        return (context, cancellationToken) => new ValueTask(run(context, cancellationToken));
    }
}
