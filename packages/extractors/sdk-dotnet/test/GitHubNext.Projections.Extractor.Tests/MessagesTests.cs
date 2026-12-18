namespace GitHubNext.Projections.Extractor.Tests;

public class MessagesTests
{
    [Fact]
    public void FillsEachPlaceholder()
    {
        var said = Messages.Say(Messages.RequestProtocolVersion, ("version", "1"), ("protocolVersion", "0"));

        Assert.StartsWith("The extractor request has protocolVersion 1; this module speaks 0.", said, StringComparison.Ordinal);
    }

    [Fact]
    public void NeverReadsAValueForPlaceholders()
    {
        Assert.Equal("a {b} c", Messages.Say("a {a} c", ("a", "{b}"), ("b", "B")));
    }

    [Fact]
    public void LeavesAPlaceholderWithoutAValue()
    {
        Assert.Equal("{a} and {unclosed", Messages.Say("{a} and {unclosed"));
    }

    [Fact]
    public void SaysTheContractsLimitsAsTheContractDoes()
    {
        Assert.Equal(64 * 1024, Contract.MaxStderr);
        Assert.Equal("graph/v0", Contract.DefaultSchema);
    }
}
