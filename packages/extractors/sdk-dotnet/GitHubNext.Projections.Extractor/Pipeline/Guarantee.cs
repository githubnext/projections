using System.Collections.Immutable;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// What a stage promises the stages after it, which they may need (decision 0231): a value,
/// <c>&lt;extractor&gt;/guarantee/&lt;name&gt;</c>, and optionally checks of the context that say whether the promise
/// holds. A library exports its guarantees beside its stages' names, each documented with what holds once it's given,
/// and names each for that state (<c>internal-stripped</c>, not <c>strip</c>):
/// <code>
/// // Holds once no internal declaration is left.
/// public static readonly Guarantee&lt;ApiContext&gt; InternalStripped = new("typescript-public-api", "internal-stripped");
/// </code>
/// Its value never equals a stage's name. A stage <see cref="Stage{TContext}.Gives"/> it, and a later one
/// <see cref="Stage{TContext}.Needs"/> it.
/// </summary>
/// <typeparam name="TContext">The context the stages share in one run, which a check reads.</typeparam>
public sealed class Guarantee<TContext>
{
    private readonly ImmutableArray<Func<TContext, bool>> _checks;

    /// <summary>
    /// The guarantee <paramref name="name"/> of the extractor <paramref name="extractor"/>, without a check: each is
    /// lowercase words joined by hyphens, starting with a letter (<c>typescript-public-api</c>,
    /// <c>internal-stripped</c>), as a stage's namespace and name are.
    /// </summary>
    /// <param name="extractor">The extractor that gives it, such as <c>typescript-public-api</c>.</param>
    /// <param name="name">The state it promises, such as <c>internal-stripped</c>.</param>
    /// <exception cref="ArgumentException">
    /// The extractor or name isn't lowercase words joined by hyphens; the message is the SDK contract's.
    /// </exception>
    public Guarantee(string extractor, string name)
    {
        ArgumentNullException.ThrowIfNull(extractor);
        ArgumentNullException.ThrowIfNull(name);
        if (!ExtensionNamespace.Pattern().IsMatch(extractor) || !ExtensionNamespace.Pattern().IsMatch(name))
        {
            throw new ArgumentException(Messages.Say(Messages.GuaranteeName, ("extractor", extractor), ("name", name)));
        }

        Value = $"{extractor}/guarantee/{name}";
        _checks = [];
    }

    private Guarantee(string value, ImmutableArray<Func<TContext, bool>> checks)
    {
        Value = value;
        _checks = checks;
    }

    /// <summary>Its value: <c>&lt;extractor&gt;/guarantee/&lt;name&gt;</c>.</summary>
    public string Value { get; }

    /// <summary>Whether it carries a check: one of its own, or those a replacement keeps.</summary>
    public bool IsChecked => !_checks.IsEmpty;

    /// <summary>
    /// This guarantee, checked: once a stage that gives it has run, <paramref name="check"/> says whether its promise
    /// holds of the context, which it doesn't change, and the run fails when it doesn't. Give one where it's cheap and
    /// meaningful. Checked again, each check must hold.
    /// </summary>
    /// <param name="check">Whether the promise holds of the context.</param>
    public Guarantee<TContext> Checked(Func<TContext, bool> check)
    {
        ArgumentNullException.ThrowIfNull(check);
        return new Guarantee<TContext>(Value, _checks.Add(check));
    }

    /// <inheritdoc/>
    public override string ToString() => Value;

    /// <summary>Whether each of its checks finds its promise holds of <paramref name="context"/>.</summary>
    internal bool Holds(TContext context) => _checks.All(check => check(context));

    /// <summary>
    /// This guarantee, as a replacement gives it in place of a stage that gave <paramref name="replaced"/>: without a
    /// check of its own, it keeps every check the replaced stage declared of it, all of which must hold.
    /// </summary>
    internal Guarantee<TContext> Keeping(IEnumerable<Guarantee<TContext>> replaced)
    {
        if (IsChecked)
        {
            return this;
        }

        var kept = replaced
            .Where(old => string.Equals(old.Value, Value, StringComparison.Ordinal))
            .SelectMany(old => old._checks);
        return new Guarantee<TContext>(Value, [.. kept]);
    }
}
