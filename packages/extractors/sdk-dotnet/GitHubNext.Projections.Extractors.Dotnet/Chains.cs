using System.Text;
using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.Dotnet;

/// <summary>
/// An error with what was being done when it happened: its message is <see cref="Context" />, then the message of the
/// error it wraps, after <c>": "</c>, so a chain of them reads <c>outer: inner: innermost</c>.
/// </summary>
internal sealed class ContextException : InvalidOperationException
{
    /// <summary><paramref name="inner" />, with <paramref name="context" /> before its message.</summary>
    internal ContextException(string context, Exception inner)
        : base($"{context}: {inner.Message}", inner)
    {
        Context = context;
    }

    /// <summary>What was being done.</summary>
    internal string Context { get; }
}

/// <summary>The failed tool in an error's chain, found and rewritten through the contexts around it.</summary>
internal static class Chains
{
    /// <summary>The failed tool in <paramref name="error" />'s chain of contexts, if any.</summary>
    internal static ToolFailedException? Failure(Exception error)
    {
        for (Exception? cause = error; cause is not null; cause = (cause as ContextException)?.InnerException)
        {
            if (cause is ToolFailedException failure)
            {
                return failure;
            }
        }

        return null;
    }

    /// <summary>Whether <paramref name="error" />'s chain holds a <typeparamref name="T" />.</summary>
    internal static bool Holds<T>(Exception error)
        where T : Exception
    {
        for (Exception? cause = error; cause is not null; cause = cause.InnerException)
        {
            if (cause is T)
            {
                return true;
            }
        }

        return false;
    }

    /// <summary>
    /// <paramref name="error" /> with the failed tool in its chain of contexts replaced by what
    /// <paramref name="rewrite" /> makes of it (kept when that is <see langword="null" />), each context's message said
    /// again around it; <paramref name="error" /> itself when nothing changed.
    /// </summary>
    internal static Exception Rewritten(Exception error, Func<ToolFailedException, ToolFailedException?> rewrite)
    {
        switch (error)
        {
            case ToolFailedException failure:
                return rewrite(failure) ?? failure;
            case ContextException { InnerException: { } inner } context:
                var rewritten = Rewritten(inner, rewrite);
                return ReferenceEquals(rewritten, inner) ? context : new ContextException(context.Context, rewritten);
            default:
                return error;
        }
    }

    /// <summary><paramref name="failure" /> as if the tool had written <paramref name="stdout" /> and <paramref name="stderr" />.</summary>
    internal static ToolFailedException Saying(ToolFailedException failure, ReadOnlyMemory<byte> stdout, string stderr) =>
        new(failure.Tool ?? "", failure.ExitCode, stdout, Encoding.UTF8.GetBytes(stderr));
}
