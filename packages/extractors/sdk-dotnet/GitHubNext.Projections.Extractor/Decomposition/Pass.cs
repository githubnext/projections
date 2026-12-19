namespace GitHubNext.Projections.Extractor;

/// <summary>
/// One named step of a composition (<see cref="Passes{TState}"/>): it reads and adds to the state a run shares, such
/// as the facts a library loaded and the <see cref="Graph"/> it draws. Its name is a stable extension point: an
/// extension puts its own passes before or after it, replaces it or removes it by name.
/// </summary>
/// <typeparam name="TState">The state the composition's passes share in one run, which the library names.</typeparam>
public sealed class Pass<TState>
{
    private readonly Func<TState, CancellationToken, ValueTask> _run;

    /// <summary>A pass named <paramref name="name"/> that runs <paramref name="run"/> over the state.</summary>
    /// <param name="name">The pass's name, unique in its composition.</param>
    /// <param name="run">What the pass does; an exception fails the run.</param>
    public Pass(string name, Action<TState> run)
        : this(name, Synchronous(run))
    {
    }

    /// <summary>A pass named <paramref name="name"/> that runs <paramref name="run"/>, asynchronously, over the state.</summary>
    /// <param name="name">The pass's name, unique in its composition.</param>
    /// <param name="run">What the pass does; an exception fails the run.</param>
    public Pass(string name, Func<TState, Task> run)
        : this(name, Asynchronous(run))
    {
    }

    /// <summary>
    /// A pass named <paramref name="name"/> that runs <paramref name="run"/>, asynchronously, over the state, with the
    /// run's cancellation token.
    /// </summary>
    /// <param name="name">The pass's name, unique in its composition.</param>
    /// <param name="run">What the pass does; an exception fails the run.</param>
    public Pass(string name, Func<TState, CancellationToken, Task> run)
        : this(name, Asynchronous(run))
    {
    }

    private Pass(string name, Func<TState, CancellationToken, ValueTask> run)
    {
        ArgumentException.ThrowIfNullOrEmpty(name);
        Name = name;
        _run = run;
    }

    /// <summary>The pass's name, unique in its composition.</summary>
    public string Name { get; }

    /// <summary>Runs the pass over <paramref name="state"/>, alone: a composition runs its passes in order.</summary>
    /// <param name="state">The state the run shares.</param>
    /// <param name="cancellationToken">Cancels the run.</param>
    public ValueTask RunAsync(TState state, CancellationToken cancellationToken = default) => _run(state, cancellationToken);

    /// <inheritdoc/>
    public override string ToString() => Name;

    private static Func<TState, CancellationToken, ValueTask> Synchronous(Action<TState> run)
    {
        ArgumentNullException.ThrowIfNull(run);
        return (state, _) =>
        {
            run(state);
            return ValueTask.CompletedTask;
        };
    }

    private static Func<TState, CancellationToken, ValueTask> Asynchronous(Func<TState, Task> run)
    {
        ArgumentNullException.ThrowIfNull(run);
        return (state, _) => new ValueTask(run(state));
    }

    private static Func<TState, CancellationToken, ValueTask> Asynchronous(Func<TState, CancellationToken, Task> run)
    {
        ArgumentNullException.ThrowIfNull(run);
        return (state, cancellationToken) => new ValueTask(run(state, cancellationToken));
    }
}
