namespace GitHubNext.Projections.Extractor;

/// <summary>
/// What a failure report's summary shares of an exception the extractor doesn't throw with <see cref="Extractor.Fail"/>
/// (.decisions/0034-failure-summaries-are-the-sdks-words.md). Either way the exception goes to stderr, the run's log the
/// summary points to.
/// </summary>
public enum Summaries
{
    /// <summary>
    /// Only the SDK's words, the default: which stage failed, which tool and how, else the exception's type. Throw
    /// <see cref="Extractor.Fail"/> to share a reason.
    /// </summary>
    Sdk,

    /// <summary>
    /// The exception's message, then each inner exception's, outermost first, a tool's error still said only in the
    /// SDK's words. The messages are shared beyond the run's log (a pull request comment, a CI artifact): you are
    /// responsible for none of them holding a tool's output or a secret.
    /// </summary>
    Messages,
}
