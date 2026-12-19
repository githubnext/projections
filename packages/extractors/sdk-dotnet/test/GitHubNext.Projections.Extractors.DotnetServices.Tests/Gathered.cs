using System.Reflection;
using GitHubNext.Projections.Extractors.DotnetServices;

namespace GitHubNext.Projections.Extractors.Tests.DotnetServices;

/// <summary>
/// The service collection the .NET helper read from the Fernhollow fixture (<c>fixtures/fernhollow.facts.json</c>,
/// pinned by dotnet-di's native output test), read by the library itself, as <see cref="DotnetDi.ReadModel"/> reads the
/// helper's facts. The format is private, so its reader is internal, and the library gives no assembly its internals:
/// this reaches the reader by reflection, and the tests use the model's public API alone.
/// </summary>
internal static class Gathered
{
    private const BindingFlags Internal = BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.Static;

    /// <summary>Where the test's fixtures are copied.</summary>
    public static string Fixture(string name) => Path.Combine(AppContext.BaseDirectory, "fixtures", name);

    /// <summary>Fernhollow's service collection.</summary>
    public static ServicesModel Fernhollow()
    {
        var library = typeof(ServicesModel).Assembly;
        var kinds = library.GetType("GitHubNext.Projections.Extractors.Dotnet.DiFacts", throwOnError: true)!.GetProperty("Kinds", Internal)!.GetValue(null)!;
        var read = library.GetType("GitHubNext.Projections.Extractors.Dotnet.Facts", throwOnError: true)!.GetMethod("Read", Internal, [typeof(string), kinds.GetType()])!;
        var facts = read.Invoke(null, [File.ReadAllText(Fixture("fernhollow.facts.json")), kinds]);
        return (ServicesModel)typeof(ServicesModel).GetMethod("Of", Internal)!.Invoke(null, [facts])!;
    }
}
