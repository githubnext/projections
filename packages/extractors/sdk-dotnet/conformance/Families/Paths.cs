using System.Text.Json.Nodes;

namespace GitHubNext.Projections.Extractor.Conformance;

/// <summary>A paths case: a path of the case's root read, a project's path joined, or why Windows can't create a name.</summary>
internal static class PathsFamily
{
    internal static JsonNode? Answer(JsonObject testCase)
    {
        if (testCase["windows"]?.GetValue<string>() is { } name)
        {
            return RepositoryPaths.WindowsReason(name) is { } reason ? JsonValue.Create(reason) : null;
        }

        if (testCase["project"]?.GetValue<string>() is { } project)
        {
            return RepositoryPaths.Join(project, testCase["relative"]?.GetValue<string>() ?? "");
        }

        var root = testCase["root"]?.GetValue<string>() ?? throw new InvalidOperationException("no root");
        var read = RepositoryPaths.Resolve(
            root,
            testCase["read"]?.GetValue<string>() ?? "",
            allowFinalSymlink: testCase["finalSymlink"]?.GetValue<bool>() ?? false,
            allowMissing: testCase["missing"]?.GetValue<bool>() ?? false);
        return Slashed(Path.GetRelativePath(root, read));
    }

    /// <summary><paramref name="path" /> with this platform's separator as <c>/</c>; the root itself is empty.</summary>
    private static string Slashed(string path) =>
        path == "." ? "" : path.Replace(Path.DirectorySeparatorChar, '/');
}
