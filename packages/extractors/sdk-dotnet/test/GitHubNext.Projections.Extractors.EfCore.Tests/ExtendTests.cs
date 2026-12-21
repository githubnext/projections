using GitHubNext.Projections.Extractor;
using GitHubNext.Projections.Extractor.Testing;
using GitHubNext.Projections.Extractors.EfCore;

namespace GitHubNext.Projections.Extractors.Tests.EfCore;

/// <summary>The README's Extending example, built as an extension builds it: on the library's public API alone.</summary>
public class ExtendTests
{
    /// <summary>
    /// A house convention, the README's Extending example: every table needs a primary key, and one without it is drawn
    /// as a finding in the convention's own namespace, linked to its table, while the built-in's items stay as they were.
    /// </summary>
    [Fact]
    public void AConventionComposesOnTheDefaultsAndKeepsTheBuiltInsItems()
    {
        var conventions = new ExtensionNamespace("conventions", EfCoreSchema.Reserved);
        var keyed = new Stage<SchemaContext>("tables-have-primary-keys", context =>
        {
            var keyedTables = context.Model.Keys.Where(key => key.Primary).Select(key => key.Table).ToHashSet(StringComparer.Ordinal);
            foreach (var table in context.Model.Tables.Where(table => !keyedTables.Contains(table.Id)))
            {
                var finding = context.Graph.Draw(new Entity
                {
                    Id = conventions.Id($"no-primary-key:{table.Id}"),
                    Kind = "finding",
                    Label = $"{table.Name} has no primary key",
                });
                context.Graph.Connect("flags", finding, table.Id);
            }
        });
        var unkeyed = Gathered.Model(customersKeyed: false);
        var stages = EfCoreSchema.Defaults().After(EfCoreSchema.StageKeys, keyed);

        var composition = Preservation.Compose(
            () => EfCoreSchema.Draw(unkeyed),
            () => EfCoreSchema.Draw(unkeyed, stages));

        Assert.Equal(
            ["conventions:no-primary-key:table:[null,\"customers\"]", "flags:conventions:no-primary-key:table:[null,\"customers\"]->table:[null,\"customers\"]"],
            composition.Added);

        // Two tables of one name in two schemas are two findings.
        var archived = new SchemaModel
        {
            Tables = [new("table:[\"archive\",\"orders\"]", "orders", "archive"), new("table:[\"sales\",\"orders\"]", "orders", "sales")],
        };
        Assert.Equal(2, EfCoreSchema.Draw(archived, stages).Entities.Count(entity => entity.Kind == "finding"));
    }
}
