using GitHubNext.Projections.Extractors.EfCore;

namespace GitHubNext.Projections.Extractors.Tests.EfCore;

/// <summary>Two tables, with one of each thing the relational model holds, as the helper reads them.</summary>
internal static class Gathered
{
    /// <summary>The <c>customers</c> table's ID, without a schema.</summary>
    public const string Customers = "table:[null,\"customers\"]";

    /// <summary>The <c>sales.orders</c> table's ID.</summary>
    public const string Orders = "table:[\"sales\",\"orders\"]";

    /// <summary>
    /// The model. The customers table's key is its primary key when <paramref name="primary"/>, else a unique one, and it
    /// has none unless <paramref name="customersKeyed"/>.
    /// </summary>
    public static SchemaModel Model(bool primary = true, bool customersKeyed = true) => new()
    {
        Tables = [new(Customers, "customers"), new(Orders, "orders", "sales", "Placed orders")],
        Columns =
        [
            new(Customers + ":column:\"Id\"", Customers, "Id", "INTEGER") { ValueGeneration = ["OnAdd"] },
            new(Orders + ":column:\"Id\"", Orders, "Id", "INTEGER") { ValueGeneration = ["OnAdd"] },
            new(Orders + ":column:\"CustomerId\"", Orders, "CustomerId", "INTEGER") { ValueGeneration = ["Never"] },
            new(Orders + ":column:\"Total\"", Orders, "Total", "decimal(18,2)")
            {
                Nullable = true, Precision = 18, Scale = 2, DefaultValue = "0", Comment = "", ValueGeneration = ["Never"],
            },
        ],
        Keys =
        [
            .. customersKeyed ? [new Key(Customers + ":key:\"PK_customers\"", Customers, "PK_customers", primary, ["Id"])] : Array.Empty<Key>(),
            new(Orders + ":key:\"PK_orders\"", Orders, "PK_orders", true, ["Id"]),
        ],
        Indexes =
        [
            new(Orders + ":index:\"IX_orders_CustomerId_Total\"", Orders, "IX_orders_CustomerId_Total", ["CustomerId", "Total"], false)
            {
                Descending = [false, true],
            },
        ],
        CheckConstraints = [new(Orders + ":check:\"CK_orders_total\"", Orders, "CK_orders_total", "Total >= 0")],
        ForeignKeys =
        [
            new(Orders + ":foreign-key:\"FK_orders_customers_CustomerId\"", Orders, "FK_orders_customers_CustomerId", Customers, ["CustomerId"], ["Id"], "Cascade"),
        ],
    };
}
