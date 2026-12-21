namespace GitHubNext.Projections.Extractors.Dotnet.Tests;

public sealed class DotnetOutputTests
{
    [Fact]
    public void OutputWithoutTheHelpersSummaryIsLeftAsItIs() =>
        Assert.Null(DotnetOutput.SummaryFirst("Unhandled exception. System.Exception: crashed before Main caught it"));

    [Fact]
    public void AMarkerQuotedInAMessageIsTheMessages() =>
        Assert.StartsWith(
            "System.InvalidOperationException: it said",
            DotnetOutput.SummaryFirst($"{DotnetOutput.FailureMarker}\nSystem.InvalidOperationException: it said {DotnetOutput.FailureMarker} inline\n"),
            StringComparison.Ordinal);

    [Fact]
    public void WhatIsCutFromAHelpersOutputSaysWhereTheWholeErrorIs()
    {
        var shown = DotnetOutput.SummaryFirst(
            $"app log\n{DotnetOutput.TraceMarker}\nat Main\n{DotnetOutput.FailureMarker}\nSystem.InvalidOperationException: it failed\n");

        Assert.Equal(
            "System.InvalidOperationException: it failed\nat Main\n[1 more line of output omitted; the whole error is in the run's log]\n",
            shown);
    }

    [Theory]
    [InlineData("https://feed.example?owner=a@b.example")]
    [InlineData("https://feed.example#a@b")]
    public void AnAtSignAfterTheAuthorityIsNoCredential(string url) => Assert.Equal(url, DotnetOutput.WithoutCredentials(url));

    [Theory]
    [InlineData("/r/A.cs(3,9): error CS0103: The name 'x' does not exist [/r/A.csproj]", "Error")]
    [InlineData("/r/A.csproj : error NU1301: Unable to load the service index", "Error")]
    [InlineData("/sdk/NuGet.targets(198,5): error : Could not find file 'x'.", "Error")]
    [InlineData("MSBUILD : error MSB1009: Project file does not exist.", "Error")]
    [InlineData("error NETSDK1147: To build this project, the following workloads must be installed", "Error")]
    [InlineData("/r/A.cs(9,5): warning CA1822: Member 'Run' does not access instance data; an error: maybe", "Warning")]
    [InlineData("Build FAILED.", "Other")]
    [InlineData("/r/errors/A.cs is fine", "Other")]
    public void LinesAreErrorsWarningsOrNeither(string line, string kind) => Assert.Equal(Enum.Parse<LineKind>(kind), DotnetOutput.Kind(line));

    [Fact]
    public void CredentialsAreLeftOutBeforeALongLineIsCut()
    {
        var token = new string('t', 700);
        var line = $"/r/A.csproj : error NU1301: Unable to load the service index for source https://build:{token}@feed.test/v3/index.json.";

        var shown = DotnetOutput.ErrorsFirst(line)!;

        Assert.DoesNotContain("ttt", shown, StringComparison.Ordinal);
        Assert.DoesNotContain("build:", shown, StringComparison.Ordinal);
        Assert.Contains("https://feed.test/v3/index.json.", shown, StringComparison.Ordinal);
    }
}
