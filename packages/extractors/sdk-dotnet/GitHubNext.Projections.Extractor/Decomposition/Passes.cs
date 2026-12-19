using System.Collections;
using System.Collections.Immutable;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// An ordered, immutable composition of named passes: a library's defaults, or an extension of them. Each operation
/// (<see cref="Before"/>, <see cref="After"/>, <see cref="Replace"/>, <see cref="Without"/>) returns a new composition
/// and leaves this one as it is. A composition is checked as it is composed: an operation that names a pass the
/// composition doesn't have, or that leaves it two passes with one name, throws an
/// <see cref="InvalidOperationException"/> saying so, so no pass runs in a composition that isn't what its author
/// meant.
/// </summary>
/// <typeparam name="TState">The state the passes share in one run, which the library names.</typeparam>
public sealed class Passes<TState> : IReadOnlyList<Pass<TState>>
{
    private const string Separator = ", ";

    private readonly ImmutableArray<Pass<TState>> _passes;

    /// <summary>A composition of <paramref name="passes"/>, in the order they run.</summary>
    /// <param name="passes">The passes, each with a name none of the others has.</param>
    /// <exception cref="InvalidOperationException">Two of the passes have one name.</exception>
    public Passes(params IEnumerable<Pass<TState>> passes)
    {
        ArgumentNullException.ThrowIfNull(passes);
        _passes = [.. passes];
        foreach (var pass in _passes)
        {
            ArgumentNullException.ThrowIfNull(pass, nameof(passes));
        }

        Names = [.. _passes.Select(pass => pass.Name)];
        var seen = new HashSet<string>(StringComparer.Ordinal);
        foreach (var name in Names)
        {
            if (!seen.Add(name))
            {
                throw new InvalidOperationException(
                    Messages.Say(Messages.PassDuplicate, ("name", name), ("passes", string.Join(Separator, Names))));
            }
        }
    }

    /// <summary>The passes' names, in the order they run.</summary>
    public IReadOnlyList<string> Names { get; }

    /// <summary>How many passes the composition has.</summary>
    public int Count => _passes.Length;

    /// <summary>The pass at <paramref name="index"/>, in the order they run.</summary>
    /// <param name="index">The pass's position, from 0.</param>
    public Pass<TState> this[int index] => _passes[index];

    /// <summary>This composition with <paramref name="passes"/> put before the pass named <paramref name="name"/>.</summary>
    /// <param name="name">The pass to run them before.</param>
    /// <param name="passes">The passes to add, in the order they run.</param>
    /// <exception cref="InvalidOperationException">
    /// The composition has no pass named <paramref name="name"/>, or would have two passes with one name.
    /// </exception>
    public Passes<TState> Before(string name, params IEnumerable<Pass<TState>> passes)
    {
        var at = IndexOf(name, "before");
        return new Passes<TState>(_passes.InsertRange(at, passes));
    }

    /// <summary>This composition with <paramref name="passes"/> put after the pass named <paramref name="name"/>.</summary>
    /// <param name="name">The pass to run them after.</param>
    /// <param name="passes">The passes to add, in the order they run.</param>
    /// <exception cref="InvalidOperationException">
    /// The composition has no pass named <paramref name="name"/>, or would have two passes with one name.
    /// </exception>
    public Passes<TState> After(string name, params IEnumerable<Pass<TState>> passes)
    {
        var at = IndexOf(name, "after");
        return new Passes<TState>(_passes.InsertRange(at + 1, passes));
    }

    /// <summary>This composition with <paramref name="pass"/> in place of the pass named <paramref name="name"/>.</summary>
    /// <param name="name">The pass to replace.</param>
    /// <param name="pass">The pass to run instead.</param>
    /// <exception cref="InvalidOperationException">
    /// The composition has no pass named <paramref name="name"/>, or would have two passes with one name.
    /// </exception>
    public Passes<TState> Replace(string name, Pass<TState> pass)
    {
        var at = IndexOf(name, "in place of");
        return new Passes<TState>(_passes.SetItem(at, pass));
    }

    /// <summary>This composition without the pass named <paramref name="name"/>.</summary>
    /// <param name="name">The pass to remove.</param>
    /// <exception cref="InvalidOperationException">The composition has no pass named <paramref name="name"/>.</exception>
    public Passes<TState> Without(string name)
    {
        var at = IndexOf(name, "without");
        return new Passes<TState>(_passes.RemoveAt(at));
    }

    /// <summary>
    /// Runs each pass over <paramref name="state"/>, in order, waiting for each, and stops at the first that fails.
    /// </summary>
    /// <param name="state">The state the passes share.</param>
    /// <exception cref="PassFailedException">A pass failed; its exception is the inner exception.</exception>
    public void Run(TState state)
    {
        foreach (var pass in _passes)
        {
            try
            {
                var running = pass.RunAsync(state);
                if (!running.IsCompletedSuccessfully)
                {
                    running.AsTask().GetAwaiter().GetResult();
                }
            }
            catch (Exception failure) when (failure is not OperationCanceledException)
            {
                throw new PassFailedException(pass.Name, failure);
            }
        }
    }

    /// <summary>
    /// Runs each pass over <paramref name="state"/>, in order, awaiting each, and stops at the first that fails.
    /// </summary>
    /// <param name="state">The state the passes share.</param>
    /// <param name="cancellationToken">Cancels the run; each pass that takes a token is given it.</param>
    /// <exception cref="PassFailedException">A pass failed; its exception is the inner exception.</exception>
    public async Task RunAsync(TState state, CancellationToken cancellationToken = default)
    {
        foreach (var pass in _passes)
        {
            cancellationToken.ThrowIfCancellationRequested();
            try
            {
                await pass.RunAsync(state, cancellationToken).ConfigureAwait(false);
            }
            catch (Exception failure) when (failure is not OperationCanceledException)
            {
                throw new PassFailedException(pass.Name, failure);
            }
        }
    }

    /// <inheritdoc/>
    public IEnumerator<Pass<TState>> GetEnumerator() => ((IEnumerable<Pass<TState>>)_passes).GetEnumerator();

    IEnumerator IEnumerable.GetEnumerator() => GetEnumerator();

    /// <inheritdoc/>
    public override string ToString() => string.Join(Separator, Names);

    private int IndexOf(string name, string place)
    {
        ArgumentNullException.ThrowIfNull(name);
        for (var at = 0; at < _passes.Length; at++)
        {
            if (string.Equals(_passes[at].Name, name, StringComparison.Ordinal))
            {
                return at;
            }
        }

        throw new InvalidOperationException(
            Messages.Say(Messages.PassMissing, ("place", place), ("name", name), ("passes", string.Join(Separator, Names))));
    }
}
