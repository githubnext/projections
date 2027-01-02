namespace GitHubNext.Projections.Extractor.Tests;

public class PipelineTests
{
    private static Stage<List<string>> Recording(string name) => new(name, ran => ran.Add(name));

    private static readonly Pipeline<List<string>> Defaults = new(Recording("tables"), Recording("uses"), Recording("dependencies"));

    [Fact]
    public void EachOperationReturnsANewCompositionAndLeavesTheOriginal()
    {
        var extended = Defaults
            .Before("uses", Recording("mine"))
            .After("dependencies", Recording("last"))
            .Replace("tables", Recording("my-tables"))
            .Without("uses");

        Assert.Equal(["my-tables", "mine", "dependencies", "last"], extended.Names);
        Assert.Equal(["tables", "uses", "dependencies"], Defaults.Names);
    }

    [Fact]
    public void AStageThePipelineLacksFailsWithTheSharedMessage()
    {
        var error = Assert.Throws<InvalidOperationException>(() => Defaults.Before("flags", Recording("mine")));

        Assert.Equal(
            "the pipeline was to run a stage before `flags`, which it doesn't have; its stages are tables, uses, dependencies",
            error.Message);
    }

    [Fact]
    public void TwoStagesWithOneNameAreRejectedWhenComposed()
    {
        var error = Assert.Throws<InvalidOperationException>(() => Defaults.After("uses", Recording("tables")));

        Assert.Equal("the pipeline has two stages named `tables`; its stages are tables, uses, tables, dependencies", error.Message);
    }

    [Fact]
    public async Task StagesRunInOrderAndAsynchronousOnesAreAwaited()
    {
        var stages = Defaults.After("tables", new Stage<List<string>>("later", async ran =>
        {
            await Task.Yield();
            ran.Add("later");
        }));
        var ran = new List<string>();
        var ranAsync = new List<string>();

        stages.Run(ran);
        await stages.RunAsync(ranAsync, TestContext.Current.CancellationToken);

        Assert.Equal(["tables", "later", "uses", "dependencies"], ran);
        Assert.Equal(ran, ranAsync);
    }

    [Fact]
    public void AStageThatFailsTheExtractorIsReportedAsTheFailure()
    {
        var failure = GitHubNext.Projections.Extractor.Extractor.Fail("The build failed");
        var stages = Defaults.Before("uses", new Stage<List<string>>("build", _ => throw failure));

        var error = Assert.Throws<StageFailedException>(() => stages.Run([]));

        Assert.Same(failure, GitHubNext.Projections.Extractor.Extractor.Failure(error));
        Assert.Null(GitHubNext.Projections.Extractor.Extractor.Failure(new FormatException("no table")));
    }

    [Fact]
    public void TheRunStopsAtTheFirstFailingStageAndNamesIt()
    {
        var stages = Defaults.Before("uses", new Stage<List<string>>("broken", _ => throw new FormatException("no table")));
        var ran = new List<string>();

        var error = Assert.Throws<StageFailedException>(() => stages.Run(ran));

        Assert.Equal("broken", error.StageName);
        Assert.IsType<FormatException>(error.InnerException);
        Assert.Equal(["tables"], ran);
    }

    [Fact]
    public async Task AReplacementKeepsEveryCheckTheStageItReplacesDeclares()
    {
        var stripped = new Guarantee<List<string>>("typescript-public-api", "internal-stripped");
        var strip = Recording("strip").Gives(stripped.Checked(_ => true), stripped.Checked(_ => false));
        var stages = new Pipeline<List<string>>(strip).Replace("strip", Recording("wrapped").Gives(stripped));

        var error = await Assert.ThrowsAsync<InvalidOperationException>(
            () => stages.RunAsync([], TestContext.Current.CancellationToken));

        Assert.Equal(
            "`wrapped` gives `typescript-public-api/guarantee/internal-stripped`, which doesn't hold once it has run",
            error.Message);
    }

    [Fact]
    public void AReplacementKeepsACheckTheStageItReplacesDeclaresAfterAnUncheckedOne()
    {
        var stripped = new Guarantee<List<string>>("typescript-public-api", "internal-stripped");
        var strip = Recording("strip").Gives(stripped).Gives(stripped.Checked(_ => false));
        var stages = new Pipeline<List<string>>(strip).Replace("strip", Recording("wrapped").Gives(stripped));

        Assert.Throws<InvalidOperationException>(() => stages.Run([]));
    }

    [Fact]
    public void AGraphKeepsTheFirstItemOfAnIdAndWritesThemInOrdinalOrder()
    {
        var graph = new Graph("module");
        graph.Add(new Entity { Id = "module:b", Kind = "module", Label = "first" });
        graph.Add(new Entity { Id = "module:b", Kind = "module", Label = "second" });
        graph.Add(new Entity { Id = "module:B", Kind = "module", Label = "upper" });
        var id = graph.Connect("contains", "module:b", "module:B");

        Assert.Equal(["module:B", "module:b"], graph.Entities().Select(entity => entity.Id));
        Assert.Equal("first", graph.Entities()[1].Label);
        Assert.Equal("contains:module:b->module:B", id);
        Assert.Equal([id], graph.ToExtraction("graph/v0").Relationships.Select(relationship => relationship.Id));
    }

    [Fact]
    public void AGraphKeepsItsOwnCopyOfAnItem()
    {
        var graph = new Graph();
        var entity = new Entity { Id = "cache:redis", Kind = "service", Label = "redis" };
        graph.Draw(entity);

        entity.Label = "changed";

        Assert.Equal("redis", graph.Entities()[0].Label);
    }

    [Theory]
    [InlineData("module:billing")]
    [InlineData("no-namespace")]
    [InlineData("Larkspur:billing")]
    [InlineData("larkspur:")]
    public void AnExtensionDrawsOnlyInANamespaceOfItsOwn(string id)
    {
        var graph = new Graph("module");

        Assert.Throws<ArgumentException>(() => graph.Draw(new Entity { Id = id, Kind = "module", Label = "billing" }));
    }

    [Fact]
    public void AnEntityAndARelationshipDontShareAnId()
    {
        var graph = new Graph();
        graph.Add(new Entity { Id = "a", Kind = "service", Label = "a" });

        Assert.Throws<InvalidOperationException>(() =>
            graph.Connect(new Relationship { Id = "a", Kind = "calls", From = "a", To = "a" }));
    }
}
