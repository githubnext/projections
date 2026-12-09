using Microsoft.EntityFrameworkCore;

namespace MinimalHost;

public interface IGreeter { }
public sealed class Greeter : IGreeter { }

public sealed class Item
{
    public int Id { get; set; }
    public string Name { get; set; } = "";
}

public sealed class ShopContext(DbContextOptions<ShopContext> options) : DbContext(options)
{
    // A mixed-order index: EF Core 7 and later report each column's sort order.
    protected override void OnModelCreating(ModelBuilder model) =>
        model.Entity<Item>().ToTable("items").HasIndex(item => new { item.Name, item.Id }).IsDescending(false, true);
}
