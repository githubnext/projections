using System.Collections;
using System.Globalization;
using System.Reflection;
using System.Text.Json;
using Projections.Dotnet.Facts;

namespace Projections.Dotnet;

/// <summary>The facts of a service collection (`di.`) and of an EF Core model (`efcore.`), for the C# libraries.</summary>
internal static partial class Composition
{
    /// <summary>The `di.registration` and `di.type` facts of a service collection.</summary>
    private static IEnumerable<object> GatherServices(IEnumerable services) =>
        throw new NotSupportedException("The helper doesn't gather service facts yet");

    /// <summary>
    /// The `efcore.` facts of a DbContext's or IModel's relational model: each value as <see cref="Schema"/> draws it,
    /// so the EfCore library's Defaults draw the same extraction from them.
    /// </summary>
    private static List<object> GatherSchema(object value)
    {
        var relationalModel = RelationalModel(value);
        object? Table(object table, string name) => Get(table, Metadata + "ITable", name);
        object? Column(object column, string name) => Get(column, Metadata + "IColumn", name);
        object? Index(object index, string name) => Get(index, Metadata + "ITableIndex", name);
        object? ForeignKey(object key, string name) => Get(key, Metadata + "IForeignKeyConstraint", name);
        object? Check(object check, string name) => Get(check, Metadata + "ICheckConstraint", name);

        var facts = new List<object>();
        foreach (var table in Items(Get(relationalModel, Metadata + "IRelationalModel", "Tables")))
        {
            var id = TableId(table);
            facts.Add(new EfCoreTable
            {
                Id = id,
                Name = Name(table, "ITable"),
                Schema = (string?)Table(table, "Schema"),
                Comment = (string?)Table(table, "Comment"),
            });
            foreach (var column in Items(Table(table, "Columns")))
            {
                var name = Name(column, "IColumn");
                facts.Add(new EfCoreColumn
                {
                    Id = ColumnId(table, name),
                    Table = id,
                    Name = name,
                    StoreType = (string)Column(column, "StoreType")!,
                    Nullable = (bool)Column(column, "IsNullable")!,
                    MaxLength = Integer(Column(column, "MaxLength")),
                    Precision = Integer(Column(column, "Precision")),
                    Scale = Integer(Column(column, "Scale")),
                    Unicode = (bool?)Column(column, "IsUnicode"),
                    FixedLength = (bool?)Column(column, "IsFixedLength"),
                    DefaultValue = DefaultValue(column),
                    DefaultValueSql = (string?)Column(column, "DefaultValueSql"),
                    ComputedColumnSql = (string?)Column(column, "ComputedColumnSql"),
                    Stored = (bool?)Column(column, "IsStored"),
                    Collation = (string?)Column(column, "Collation"),
                    Comment = (string?)Column(column, "Comment"),
                    ValueGeneration = [.. ValueGeneration(column)],
                });
            }
            var primaryKey = Table(table, "PrimaryKey");
            foreach (var constraint in Items(Table(table, "UniqueConstraints")))
            {
                var name = Name(constraint, "IUniqueConstraint");
                facts.Add(new EfCoreKey
                {
                    Id = id + ":key:" + JsonSerializer.Serialize(name),
                    Table = id,
                    Name = name,
                    Primary = ReferenceEquals(constraint, primaryKey),
                    Columns = [.. ColumnNames(constraint, "IUniqueConstraint")],
                });
            }
            foreach (var index in Items(Table(table, "Indexes")))
            {
                var name = Name(index, "ITableIndex");
                facts.Add(new EfCoreIndex
                {
                    Id = id + ":index:" + JsonSerializer.Serialize(name),
                    Table = id,
                    Name = name,
                    Columns = [.. ColumnNames(index, "ITableIndex")],
                    Unique = (bool)Index(index, "IsUnique")!,
                    Filter = (string?)Index(index, "Filter"),
                    Descending = Read(index, IndexDescending) is IEnumerable<bool> descending ? [.. descending] : null,
                });
            }
            foreach (var check in Items(Table(table, "CheckConstraints")))
            {
                var name = (string)Check(check, "Name")!;
                facts.Add(new EfCoreCheckConstraint
                {
                    Id = id + ":check:" + JsonSerializer.Serialize(name),
                    Table = id,
                    Name = name,
                    Sql = (string?)Check(check, "Sql"),
                });
            }
            foreach (var foreignKey in Items(Table(table, "ForeignKeyConstraints")))
            {
                var name = Name(foreignKey, "IForeignKeyConstraint");
                facts.Add(new EfCoreForeignKey
                {
                    Id = id + ":foreign-key:" + JsonSerializer.Serialize(name),
                    Table = id,
                    Name = name,
                    PrincipalTable = TableId(ForeignKey(foreignKey, "PrincipalTable")!),
                    Columns = [.. ColumnNames(foreignKey, "IForeignKeyConstraint")],
                    PrincipalColumns = [.. Items(ForeignKey(foreignKey, "PrincipalColumns")).Select(column => Name(column, "IColumn"))],
                    OnDelete = ForeignKey(foreignKey, "OnDeleteAction")!.ToString()!,
                });
            }
        }
        facts.AddRange(GatherEntities(relationalModel));
        return facts;
    }

    /// <summary>
    /// The `efcore.entity` and `efcore.property` facts of the entity model behind a relational model, each linked by ID
    /// to the tables and columns its table mappings map it to. A mapping of a type that isn't an entity type (EF Core
    /// 8's complex types) maps no entity; a view or function maps no table.
    /// </summary>
    private static IEnumerable<object> GatherEntities(object relationalModel)
    {
        var tables = new Dictionary<string, SortedSet<string>>(StringComparer.Ordinal);
        var columns = new Dictionary<(string Entity, string Property), SortedSet<string>>();
        foreach (var table in Items(Get(relationalModel, Metadata + "IRelationalModel", "Tables")))
        {
            foreach (var mapping in Items(Get(table, Metadata + "ITableBase", "EntityTypeMappings")))
            {
                // EF Core 8 maps a type (an entity type or a complex type) where EF Core 6 and 7 map an entity type.
                var type = Get(mapping, Metadata + "ITableMappingBase", "TypeBase", required: false)
                    ?? Get(mapping, Metadata + "ITableMappingBase", "EntityType");
                if (type is null || !Implements(type, Metadata + "IEntityType")) continue;
                var entity = TypeName(type);
                Collected(tables, entity).Add(TableId(table));
                foreach (var columnMapping in Items(Get(mapping, Metadata + "ITableMappingBase", "ColumnMappings")))
                {
                    var property = Get(columnMapping, Metadata + "IColumnMappingBase", "Property")!;
                    var column = Get(columnMapping, Metadata + "IColumnMappingBase", "Column")!;
                    Collected(columns, (entity, PropertyName(property))).Add(ColumnId(table, Name(column, "IColumn")));
                }
            }
        }
        var model = Get(relationalModel, Metadata + "IRelationalModel", "Model")!;
        foreach (var entityType in Items(Called(model, Metadata + "IModel", "GetEntityTypes")))
        {
            var entity = TypeName(entityType);
            var id = "entity:" + entity;
            yield return new EfCoreEntity
            {
                Id = id,
                ClrType = ClrTypeName(entityType, "IReadOnlyTypeBase"),
                Name = entity,
                Tables = [.. tables.GetValueOrDefault(entity) ?? []],
            };
            foreach (var property in Items(Called(entityType, Metadata + "IEntityType", "GetProperties")))
            {
                var name = PropertyName(property);
                yield return new EfCoreProperty
                {
                    Id = "property:" + JsonSerializer.Serialize(new[] { entity, name }),
                    Entity = id,
                    Name = name,
                    ClrType = ClrTypeName(property, "IReadOnlyPropertyBase"),
                    Columns = [.. columns.GetValueOrDefault((entity, name)) ?? []],
                };
            }
        }
    }

    /// <summary>Calls the parameterless <paramref name="method"/> a named interface of the value declares.</summary>
    private static object? Called(object target, string interfaceName, string method)
    {
        var declaring = target.GetType().GetInterfaces().FirstOrDefault(item => item.FullName == interfaceName)
            ?? throw new InvalidOperationException($"{target.GetType()} does not implement {interfaceName}");
        var declared = declaring.GetMethod(method, BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly, Type.EmptyTypes)
            ?? throw new InvalidOperationException($"{declaring.Assembly.GetName()} does not provide {interfaceName}.{method}()");
        return Invoke(() => declared.Invoke(target, null));
    }

    /// <summary>The set <paramref name="key"/> collects in <paramref name="sets"/>, added empty the first time.</summary>
    private static SortedSet<string> Collected<TKey>(Dictionary<TKey, SortedSet<string>> sets, TKey key)
        where TKey : notnull
    {
        if (!sets.TryGetValue(key, out var set)) sets[key] = set = new SortedSet<string>(StringComparer.Ordinal);
        return set;
    }

    /// <summary>An entity type's name in the model.</summary>
    private static string TypeName(object type) => (string)Get(type, Metadata + "IReadOnlyTypeBase", "Name")!;

    /// <summary>A property's name.</summary>
    private static string PropertyName(object property) => (string)Get(property, Metadata + "IReadOnlyPropertyBase", "Name")!;

    /// <summary>
    /// The CLR type of an entity type or a property, by its full name as .NET writes it without assemblies
    /// (`System.Collections.Generic.Dictionary`2[System.String,System.Object]` for a shared-type entity).
    /// </summary>
    private static string ClrTypeName(object item, string interfaceName) => ((Type)Get(item, Metadata + interfaceName, "ClrType")!).ToString();

    /// <summary>A facet EF Core reads as an `int?`, as the fact's integer.</summary>
    private static long? Integer(object? value) => value is null ? null : Convert.ToInt64(value, CultureInfo.InvariantCulture);
}
