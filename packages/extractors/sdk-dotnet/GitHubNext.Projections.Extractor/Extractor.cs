using System.Text;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// An extractor's entry point: <c>return Extractor.Main(request => …);</c>. It reads the request on stdin, runs the
/// extractor, and writes its extraction (finished: items checked and in order, the subject's presence filled in, the
/// warnings beside it) on stdout. An <see cref="ExtractorFailedException"/> (<see cref="Fail"/>) is written as a failure report
/// on stdout, and any other error to stderr; both exit with status 1.
/// </summary>
public static class Extractor
{
    /// <summary>Runs <paramref name="extract"/> as the extractor and returns the process's exit code.</summary>
    /// <param name="extract">The extractor.</param>
    /// <param name="keepReceivedJson">
    /// Whether the request keeps its JSON as it was received (<see cref="Request.ReceivedJson" />), for an extractor that
    /// gives it to a tool it runs.
    /// </param>
    public static int Main(Func<Request, Extraction> extract, bool keepReceivedJson = false)
    {
        ArgumentNullException.ThrowIfNull(extract);
        return MainAsync(request => Task.FromResult(extract(request)), keepReceivedJson).GetAwaiter().GetResult();
    }

    /// <summary>Runs <paramref name="extract"/> as the extractor and returns the process's exit code.</summary>
    /// <param name="extract">The extractor.</param>
    /// <param name="keepReceivedJson">
    /// Whether the request keeps its JSON as it was received (<see cref="Request.ReceivedJson" />), for an extractor that
    /// gives it to a tool it runs.
    /// </param>
    public static async Task<int> MainAsync(Func<Request, Task<Extraction>> extract, bool keepReceivedJson = false)
    {
        ArgumentNullException.ThrowIfNull(extract);
        Request? request = null;
        try
        {
            request = Request.ReadStdin(keepReceivedJson);
            var extraction = request.Finish(await extract(request).ConfigureAwait(false));
            using var stdout = Console.OpenStandardOutput();
            request.Write(extraction, stdout);
            return 0;
        }
        catch (Exception error) when (error is not OutOfMemoryException)
        {
            // A stage's failure arrives wrapped in its stage's; the report is the failure's, stderr says which stage.
            if (Failure(error) is { } failure)
            {
                using var stdout = Console.OpenStandardOutput();
                Request.WriteJson(Request.Report(failure, request?.Warnings ?? []), stdout);
            }

            Error(error.Message);
            return 1;
        }
    }

    /// <summary>The <see cref="ExtractorFailedException"/> <paramref name="error"/> is or wraps, if any.</summary>
    internal static ExtractorFailedException? Failure(Exception? error)
    {
        for (; error is not null; error = error.InnerException)
        {
            if (error is ExtractorFailedException failure)
            {
                return failure;
            }
        }

        return null;
    }

    /// <summary>
    /// The failure to throw when the extractor fails for <paramref name="summary"/>, the first error it found being
    /// <paramref name="first"/>: <c>throw Extractor.Fail("The build failed with 2 errors", first);</c>.
    /// </summary>
    public static ExtractorFailedException Fail(string summary, Diagnostic? first = null) => new(summary, first);

    /// <summary>Writes <c>error: message</c> to stderr, bounded as the runner reads it.</summary>
    private static void Error(string message)
    {
        var line = $"error: {message}";
        var bytes = Encoding.UTF8.GetBytes(line);
        if (bytes.Length > Contract.MaxErrorBytes)
        {
            line = Encoding.UTF8.GetString(bytes, 0, Contract.MaxErrorBytes).TrimEnd('\uFFFD');
        }

        Console.Error.WriteLine(line);
    }
}
