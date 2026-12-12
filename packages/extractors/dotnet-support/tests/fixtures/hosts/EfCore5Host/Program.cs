using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Design;

File.WriteAllText("started.txt", "The host must never start.");

namespace EfCore5Host
{
    public sealed class Order
    {
        public int Id { get; set; }
        public string Number { get; set; } = "";
        public DateTime PlacedAt { get; set; }
    }

    public sealed class BasketsContext : DbContext
    {
        public BasketsContext(DbContextOptions<BasketsContext> options) : base(options) { }

        protected override void OnModelCreating(ModelBuilder model)
        {
            var order = model.Entity<Order>().ToTable("baskets");
            order.HasIndex(item => item.Number).IsUnique();
            order.HasIndex(item => item.PlacedAt);
        }
    }

    public sealed class BasketsContextFactory : IDesignTimeDbContextFactory<BasketsContext>
    {
        public BasketsContext CreateDbContext(string[] args) =>
            new(new DbContextOptionsBuilder<BasketsContext>().UseSqlite("Data Source=:memory:").Options);
    }
}
