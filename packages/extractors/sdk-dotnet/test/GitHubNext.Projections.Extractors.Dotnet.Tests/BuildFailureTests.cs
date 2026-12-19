namespace GitHubNext.Projections.Extractors.Dotnet.Tests;

public sealed class BuildFailureTests
{
    [Fact]
    public void MsbuildErrorLinesAreParsedAndWarningsAndRepeatsLeftOut()
    {
        const string said = """
            /w/checkout/src/Engine/namespaces/VariableProvider.cs(54,34): error CS0103: The name 'SessionStateStrings' does not exist in the current context [/w/checkout/src/Engine/Engine.csproj]
            /w/checkout/src/Engine/Old.cs(3,1): warning CS0168: The variable 'x' is declared but never used [/w/checkout/src/Engine/Engine.csproj]
            /w/checkout/src/Engine/namespaces/VariableProvider.cs(54,34): error CS0103: The name 'SessionStateStrings' does not exist in the current context [/w/checkout/src/Engine/Engine.csproj]
            /w/checkout/src/App/App.csproj : error NU1301: Unable to load the service index for source https://user:secret@feed.example/v3/index.json.
            error MSB1009: Project file does not exist.

            """;

        var found = BuildFailure.Errors(said);

        Assert.Equal(3, found.Count);
        Assert.Equal(
            new MsbuildError(
                "/w/checkout/src/Engine/namespaces/VariableProvider.cs",
                54,
                34,
                "CS0103",
                "The name 'SessionStateStrings' does not exist in the current context",
                "/w/checkout/src/Engine/Engine.csproj"),
            found[0]);
        Assert.Equal(("/w/checkout/src/App/App.csproj", (ulong?)null), (found[1].Path, found[1].Line));
        Assert.DoesNotContain("secret", found[1].Message, StringComparison.Ordinal);
        Assert.Equal(((string?)null, "MSB1009"), (found[2].Path, found[2].Code));
        Assert.Null(BuildFailure.Parse("Build FAILED."));
        Assert.Null(BuildFailure.Parse("App.csproj(8,5): warning : error: optional generator unavailable [App.csproj]"));

        // Brackets in the project's path or the message don't move the project suffix.
        var bracketed = BuildFailure.Parse("/w/src/App [test]/X.cs(1,2): error CS0103: The name 'a[0]' does not exist [/w/src/App [test]/App.csproj]")!;
        Assert.Equal("/w/src/App [test]/App.csproj", bracketed.Project);
        Assert.Equal("The name 'a[0]' does not exist", bracketed.Message);

        // A bracketed path the message ends with stays the message's.
        var referenced = BuildFailure.Parse("error MSB3245: Could not resolve the reference [/w/lib/A.dll] [/w/app/App.csproj]")!;
        Assert.Equal("/w/app/App.csproj", referenced.Project);
        Assert.Equal("Could not resolve the reference [/w/lib/A.dll]", referenced.Message);

        // A ` [` inside the project's path is the path's.
        var opened = BuildFailure.Parse("error MSB4018: Failed [/work/App [/src/App.csproj]")!;
        Assert.Equal("/work/App [/src/App.csproj", opened.Project);
        Assert.Equal("Failed", opened.Message);

        // Adjacent bracketed folders are the path's too.
        Assert.Equal("/w/Lib [test] [net8]/Lib.csproj", BuildFailure.Parse("error MSB4018: Failed [/w/Lib [test] [net8]/Lib.csproj]")!.Project);

        // A multi-targeted dependency's suffix names it with the target framework it was built for.
        var targeted = BuildFailure.Parse(
            "Lib.cs(3,1): error CS0246: The type 'Gen' could not be found [/w/src/Dependency/Dependency.csproj::TargetFramework=net8.0]")!;
        Assert.Equal("/w/src/Dependency/Dependency.csproj", targeted.Project);
        Assert.Equal("The type 'Gen' could not be found", targeted.Message);

        // A tool, not a file, is no location.
        foreach (var line in new[] { "MSBUILD : error MSB1009: Project file does not exist.", "CSC : error CS0006: Metadata file 'x.dll' could not be found" })
        {
            var parsed = BuildFailure.Parse(line)!;
            Assert.Equal(((string?)null, (ulong?)null), (parsed.Path, parsed.Line));
        }
    }

    [Fact]
    public void PathsAreMadeRelativeToTheProjectElseThroughTheRepository()
    {
        var roots = new BuildFailure.Roots("/w/checkout/src/Engine", "/w/checkout");

        Assert.Equal("namespaces/A.cs", roots.Relative("/w/checkout/src/Engine/namespaces/A.cs"));
        Assert.Equal("../../shared/Common.cs", roots.Relative("/w/checkout/shared/Common.cs"));
        Assert.Equal("/elsewhere/B.cs", roots.Relative("/elsewhere/B.cs"));
    }
}
