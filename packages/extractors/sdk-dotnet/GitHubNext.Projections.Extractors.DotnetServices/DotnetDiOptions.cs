using GitHubNext.Projections.Extractor;

namespace GitHubNext.Projections.Extractors.DotnetServices;

/// <summary>
/// What <c>dotnet-di</c> reads of the definition's inputs, read here alone (decision 0019): the helper reads the rest of
/// them from the request it is given.
/// </summary>
public static class DotnetDiOptions
{
    /// <summary>
    /// Checks <c>inputs.appConfiguration</c> when the definition sets it (<see cref="DotnetDi.CheckAppConfiguration"/>),
    /// a present <see langword="null"/> too: it isn't an object.
    /// </summary>
    /// <param name="request">The extractor request.</param>
    public static void Check(Request request)
    {
        ArgumentNullException.ThrowIfNull(request);
        if (request.Inputs.TryGetPropertyValue(DotnetDi.AppConfiguration, out var configuration))
        {
            DotnetDi.CheckAppConfiguration(configuration);
        }
    }
}
