namespace GitHubNext.Projections.Extractor;

/// <summary>
/// One named step of a composition (<see cref="Pipeline{TContext}"/>): it reads and adds to the context a run shares, such
/// as the facts a library loaded and the <see cref="Graph"/> it draws. Its name is a stable extension point: an
/// extension puts its own stages before or after it, replaces it or removes it by name.
/// </summary>
/// <typeparam name="TContext">The context the composition's stages share in one run, which the library names.</typeparam>
public sealed class Stage<TContext>
{
    private readonly Func<TContext, CancellationToken, ValueTask> _run;
    private readonly IReadOnlyList<IReadOnlyList<string>> _facts = [];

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
    {
        ArgumentException.ThrowIfNullOrEmpty(name);
        Name = name;
        _run = run;
    }

    /// <summary>The stage's name, unique in its composition.</summary>
    public string Name { get; }

    /// <summary>
    /// The facts the stage writes (docs/contracts/fluency.md), each its path of keys under an item's <c>data</c>, such
    /// as <c>["contract", "sealed"]</c>: once it runs without failing, a composition records them on a context that is an
    /// <see cref="IRecordsFacts"/>, and the extraction knows them. A fact no stage that ran records is stated
    /// <c>unrecorded</c> (<see cref="Fluency.State"/>). None unless given.
    /// </summary>
    /// <exception cref="ArgumentNullException">The list, or one of its paths or keys, is null.</exception>
    public IReadOnlyList<IReadOnlyList<string>> Facts
    {
        get => _facts;
        init
        {
            ArgumentNullException.ThrowIfNull(value);
            foreach (var path in value)
            {
                ArgumentNullException.ThrowIfNull(path, nameof(value));
                foreach (var key in path)
                {
                    ArgumentNullException.ThrowIfNull(key, nameof(value));
                }
            }

            _facts = [.. value.Select(path => path.ToArray())];
        }
    }

    /// <summary>Runs the stage over <paramref name="context"/>, alone: a composition runs its stages in order.</summary>
    /// <param name="context">The context the run shares.</param>
    /// <param name="cancellationToken">Cancels the run.</param>
    public ValueTask RunAsync(TContext context, CancellationToken cancellationToken = default) => _run(context, cancellationToken);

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
