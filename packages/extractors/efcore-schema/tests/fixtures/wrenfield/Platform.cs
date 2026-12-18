using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Storage.ValueConversion;

namespace Wrenfield.Platform;

/// <summary>Wrenfield's marker for a column that holds personal data.</summary>
[AttributeUsage(AttributeTargets.Property)]
public sealed class PersonalDataAttribute(string category) : Attribute
{
    public string Category { get; } = category;
}

/// <summary>The team that owns an entity's table, or a property's column in another team's table.</summary>
[AttributeUsage(AttributeTargets.Class | AttributeTargets.Property)]
public sealed class OwnedByAttribute(string team) : Attribute
{
    public string Team { get; } = team;
}

/// <summary>Wrenfield's marker for an entity that belongs to one tenant: a shadow `TenantId` column scopes it.</summary>
public interface ITenantScoped;

/// <summary>Wrenfield's marker for an entity that is never deleted, only flagged.</summary>
public interface ISoftDeleted
{
    bool IsDeleted { get; set; }
}

/// <summary>An amount in a currency, stored as its minor units.</summary>
public readonly record struct Money(long MinorUnits);

/// <summary>Stores <see cref="Money"/> as its minor units.</summary>
public sealed class MoneyConverter() : ValueConverter<Money, long>(money => money.MinorUnits, units => new Money(units));

/// <summary>Wrenfield's model conventions, applied to every entity type a context has.</summary>
public static class Conventions
{
    /// <summary>The annotation that marks an entity or a property whose changes Wrenfield's audit log records.</summary>
    public const string Audited = "Wrenfield:Audited";

    public static void Apply(ModelBuilder model)
    {
        foreach (var entity in model.Model.GetEntityTypes().Where(entity => !entity.IsOwned()).ToList())
        {
            if (typeof(ITenantScoped).IsAssignableFrom(entity.ClrType))
                model.Entity(entity.ClrType).Property<Guid>("TenantId").HasColumnName("tenant_id");
            if (typeof(ISoftDeleted).IsAssignableFrom(entity.ClrType) && entity.BaseType is null)
                entity.SetQueryFilter(SoftDeleted(entity.ClrType));
        }
    }

    private static System.Linq.Expressions.LambdaExpression SoftDeleted(Type type)
    {
        var item = System.Linq.Expressions.Expression.Parameter(type, "item");
        var deleted = System.Linq.Expressions.Expression.Property(item, nameof(ISoftDeleted.IsDeleted));
        return System.Linq.Expressions.Expression.Lambda(System.Linq.Expressions.Expression.Not(deleted), item);
    }
}
