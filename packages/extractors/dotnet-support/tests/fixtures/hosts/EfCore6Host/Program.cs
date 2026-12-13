using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Design;

File.WriteAllText("started.txt", "The host must never start.");

namespace EfCore6Host
{
    public sealed class Order
    {
        public int Id { get; set; }
        public string Number { get; set; } = "";
        public DateTime PlacedAt { get; set; }
    }

    public sealed class OrdersContext : DbContext
    {
        public OrdersContext(DbContextOptions<OrdersContext> options) : base(options) { }

        protected override void OnModelCreating(ModelBuilder model)
        {
            var order = model.Entity<Order>().ToTable("orders");
            order.HasIndex(item => item.Number).IsUnique();
            order.HasIndex(item => item.PlacedAt);
        }
    }

    public sealed class OrdersContextFactory : IDesignTimeDbContextFactory<OrdersContext>
    {
        public OrdersContext CreateDbContext(string[] args) =>
            new(new DbContextOptionsBuilder<OrdersContext>().UseSqlite("Data Source=:memory:").Options);
    }
}
