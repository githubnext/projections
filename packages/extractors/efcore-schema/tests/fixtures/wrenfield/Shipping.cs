using Microsoft.EntityFrameworkCore;
using Wrenfield.Platform;

namespace Wrenfield.Shipping;

public sealed class Address
{
    public string Street { get; set; } = "";
    public string City { get; set; } = "";
    [PersonalData("location")]
    public string Postcode { get; set; } = "";
}

[OwnedBy("operations")]
public class Shipment : ITenantScoped, ISoftDeleted
{
    public int Id { get; set; }
    public string Reference { get; set; } = "";
    public Address Origin { get; set; } = new();
    public Address Destination { get; set; } = new();
    [OwnedBy("billing")]
    public Money Charge { get; set; }
    public bool IsDeleted { get; set; }
    public int CustomerId { get; set; }
    public Customer Customer { get; set; } = null!;
}

public sealed class ExpressShipment : Shipment
{
    public DateTime PromisedBy { get; set; }
}

[OwnedBy("accounts")]
public sealed class Customer : ITenantScoped
{
    public int Id { get; set; }
    [PersonalData("contact")]
    public string Email { get; set; } = "";
    public Money CreditLimit { get; set; }
    public ICollection<Shipment> Shipments { get; set; } = new List<Shipment>();
}

public sealed class ShippingContext : DbContext
{
    protected override void OnConfiguring(DbContextOptionsBuilder options) => options.UseSqlite("Data Source=:memory:");

    protected override void OnModelCreating(ModelBuilder model)
    {
        model.Entity<Customer>(entity =>
        {
            entity.ToTable("customers", table => table.HasComment("Who Wrenfield ships for"));
            entity.HasIndex(customer => customer.Email).IsUnique();
            entity.Property(customer => customer.CreditLimit).HasConversion<MoneyConverter>();
            entity.HasAnnotation(Conventions.Audited, true);
        });
        model.Entity<Shipment>(entity =>
        {
            entity.ToTable("shipments", table => table.HasCheckConstraint("CK_shipments_reference", "length(Reference) > 0"));
            entity.HasDiscriminator<string>("Kind").HasValue<Shipment>("standard").HasValue<ExpressShipment>("express");
            entity.OwnsOne(shipment => shipment.Origin);
            entity.OwnsOne(shipment => shipment.Destination);
            entity.Property(shipment => shipment.Charge).HasConversion<MoneyConverter>().HasAnnotation(Conventions.Audited, true);
            entity.HasOne(shipment => shipment.Customer).WithMany(customer => customer.Shipments).OnDelete(DeleteBehavior.Restrict);
            entity.HasIndex(shipment => shipment.Reference).HasFilter("IsDeleted = 0");
        });
        model.Entity<ExpressShipment>();
        Conventions.Apply(model);
    }
}
