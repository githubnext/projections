using System.Globalization;
using System.Reflection;
using System.Runtime.Loader;
using static Projections.Dotnet.Program;

namespace Projections.Dotnet;

/// <summary>The relational model graph (`efcore-schema`) of a DbContext or IModel.</summary>
internal static partial class Composition
{
    /// <summary>
    /// A relational-model member that EF Core added after EF Core 6, the oldest version `efcore-schema` supports.
    /// On an older EF Core the member doesn't exist, and the schema reads it as null.
    /// </summary>
    /// <param name="Interface">The EF Core metadata interface that declares the member.</param>
    /// <param name="Property">The member's name.</param>
    /// <param name="AddedIn">The EF Core major version that added it.</param>
    private sealed record LaterMember(string Interface, string Property, int AddedIn);

    /// <summary>
    /// `ITableIndex.IsDescending` (EF Core 7): each index column's sort order, or null when every column is
    /// ascending. EF Core 6 indexes are always ascending, so its absence means the same null EF Core 7 reports.
    /// </summary>
    private static readonly LaterMember IndexDescending = new(Metadata + "ITableIndex", "IsDescending", 7);

    /// <summary>
    /// Compatibility rule: a member newer than the application's EF Core reads as null, its value on every version
    /// that predates it, instead of failing the whole schema. Where the member exists its value is read unchanged.
    /// </summary>
    private static object? Read(object target, LaterMember member) =>
        Get(target, member.Interface, member.Property, required: false);

    /// <summary>The oldest EF Core major version `efcore-schema` reads.</summary>
    private const int OldestEfCore = 6;

    /// <summary>
    /// Rule: an application whose EF Core predates <see cref="OldestEfCore"/> fails saying so, before anything reads its
    /// model. An older EF Core's model fails in its own words otherwise (EF Core 5's "The database model hasn't been
    /// initialized"), which don't say that its version is unsupported.
    /// </summary>
    private static void RequireSupportedEfCore(object value)
    {
        var version = EfCoreAssembly(value.GetType())?.GetName().Version;
        if (version is not null && version.Major < OldestEfCore)
            throw new InvalidOperationException(
                $"EF Core {OldestEfCore} or newer with a relational provider is required; this application uses EF Core {version.ToString(3)}");
    }

    /// <summary>The application's EF Core assembly, as `type` reaches it: its DbContext base's, or the IModel it implements.</summary>
    private static Assembly? EfCoreAssembly(Type type)
    {
        for (var current = type; current is not null; current = current.BaseType)
            if (current.FullName == "Microsoft.EntityFrameworkCore.DbContext") return current.Assembly;
        return type.GetInterfaces().FirstOrDefault(declared => declared.FullName == Metadata + "IModel")?.Assembly;
    }

    /// <summary>The design-time model of a DbContext, or a supplied IModel.</summary>
    private static object Model(object value)
    {
        if (Implements(value, Metadata + "IModel")) return value;
        var context = value.GetType();
        while (context is not null && context.FullName != "Microsoft.EntityFrameworkCore.DbContext") context = context.BaseType;
        if (context is null) throw new InvalidOperationException("Factory must return DbContext or an initialized relational IModel");
        // context.GetService<IDesignTimeModel>().Model, with the application's EF Core.
        var designTimeModel = context.Assembly.GetType(Metadata + "IDesignTimeModel");
        var getService = context.Assembly.GetType("Microsoft.EntityFrameworkCore.Infrastructure.AccessorExtensions")?
            .GetMethods(BindingFlags.Public | BindingFlags.Static).SingleOrDefault(method => method.Name == "GetService" && method.IsGenericMethodDefinition);
        if (designTimeModel is null || getService is null)
            return context.GetProperty("Model")!.GetValue(value)!;
        var service = getService.MakeGenericMethod(designTimeModel).Invoke(null, [value])!;
        return Get(service, designTimeModel.FullName!, "Model")!;
    }

    private static SchemaFacts Schema(object value)
    {
        RequireSupportedEfCore(value);
        var model = Model(value);
        var relational = AppDomain.CurrentDomain.GetAssemblies().FirstOrDefault(item => item.GetName().Name == "Microsoft.EntityFrameworkCore.Relational")
            ?? AssemblyLoadContext.GetLoadContext(model.GetType().Assembly)!.LoadFromAssemblyName(new AssemblyName("Microsoft.EntityFrameworkCore.Relational"));
        var getRelationalModel = relational.GetType("Microsoft.EntityFrameworkCore.RelationalModelExtensions")?
            .GetMethods(BindingFlags.Public | BindingFlags.Static)
            .FirstOrDefault(method => method.Name == "GetRelationalModel" && method.GetParameters() is [{ ParameterType: var parameter }] && parameter.IsInstanceOfType(model))
            ?? throw new InvalidOperationException($"{relational.GetName()} does not provide GetRelationalModel; EF Core {OldestEfCore} or newer with a relational provider is required");
        var relationalModel = getRelationalModel.Invoke(null, [model])!;

        object? Table(object table, string name, bool required = true) => Get(table, Metadata + "ITable", name, required);
        object? Column(object column, string name) => Get(column, Metadata + "IColumn", name);
        string Name(object item, string interfaceName) => (string)Get(item, Metadata + interfaceName, "Name")!;
        string[] ColumnNames(object item, string interfaceName) =>
            Items(Get(item, Metadata + interfaceName, "Columns")).Select(column => Name(column, "IColumn")).ToArray();

        var facts = new SchemaFacts();
        foreach (var table in Items(Get(relationalModel, Metadata + "IRelationalModel", "Tables")))
        {
            var tableFacts = new TableFacts(Name(table, "ITable"), (string?)Table(table, "Schema"), Table(table, "Comment"));
            foreach (var column in Items(Table(table, "Columns")))
            {
                var defaultValue = Column(column, "DefaultValue");
                var mappings = Items(Column(column, "PropertyMappings")).ToArray();
                tableFacts.Columns.Add(new(Name(column, "IColumn"), new()
                {
                    // EF Core's store type is already the database's own type name.
                    ["type"] = Column(column, "StoreType"), ["databaseType"] = Column(column, "StoreType"), ["nullable"] = Column(column, "IsNullable"),
                    ["maxLength"] = Column(column, "MaxLength"), ["precision"] = Column(column, "Precision"), ["scale"] = Column(column, "Scale"),
                    ["unicode"] = Column(column, "IsUnicode"), ["fixedLength"] = Column(column, "IsFixedLength"),
                    ["defaultValue"] = defaultValue is null or DBNull ? null : Convert.ToString(defaultValue, CultureInfo.InvariantCulture),
                    ["defaultValueSql"] = Column(column, "DefaultValueSql"), ["computedColumnSql"] = Column(column, "ComputedColumnSql"),
                    ["stored"] = Column(column, "IsStored"), ["collation"] = Column(column, "Collation"), ["comment"] = Column(column, "Comment"),
                    ["valueGeneration"] = mappings
                        .Select(mapping => Get(Get(mapping, Metadata + "IColumnMapping", "Property")!, Metadata + "IProperty", "ValueGenerated")!.ToString()!)
                        .Distinct().Order(StringComparer.Ordinal).ToArray()
                }, [.. mappings.Select(mapping => PropertyMapping(Get(mapping, Metadata + "IColumnMapping", "Property")!))
                    // A property a hierarchy's types share in one table is mapped once for each of them.
                    .DistinctBy(mapping => (mapping.EntityType, mapping.Property))
                    .OrderBy(mapping => mapping.EntityType, StringComparer.Ordinal).ThenBy(mapping => mapping.Property, StringComparer.Ordinal)]));
            }
            var primaryKey = Table(table, "PrimaryKey");
            foreach (var constraint in Items(Table(table, "UniqueConstraints")))
                tableFacts.Keys.Add(new(Name(constraint, "IUniqueConstraint"), ColumnNames(constraint, "IUniqueConstraint"), ReferenceEquals(constraint, primaryKey)));
            foreach (var index in Items(Table(table, "Indexes")))
                tableFacts.Indexes.Add(new(Name(index, "ITableIndex"), ColumnNames(index, "ITableIndex"),
                    Get(index, Metadata + "ITableIndex", "IsUnique"), Get(index, Metadata + "ITableIndex", "Filter"), Read(index, IndexDescending)));
            foreach (var check in Items(Table(table, "CheckConstraints")))
                tableFacts.Checks.Add(new((string)Get(check, Metadata + "ICheckConstraint", "Name")!, Get(check, Metadata + "ICheckConstraint", "Sql")));
            foreach (var foreignKey in Items(Table(table, "ForeignKeyConstraints")))
            {
                var principal = Get(foreignKey, Metadata + "IForeignKeyConstraint", "PrincipalTable")!;
                tableFacts.ForeignKeys.Add(new(Name(foreignKey, "IForeignKeyConstraint"), ColumnNames(foreignKey, "IForeignKeyConstraint"),
                    new(Name(principal, "ITable"), (string?)Table(principal, "Schema")),
                    Items(Get(foreignKey, Metadata + "IForeignKeyConstraint", "PrincipalColumns")).Select(column => Name(column, "IColumn")).ToArray(),
                    Get(foreignKey, Metadata + "IForeignKeyConstraint", "OnDeleteAction")!.ToString()!));
            }
            tableFacts.EntityTypes.AddRange(Convention(() => Items(Table(table, "EntityTypeMappings"))
                .Select(mapping => EfName(Get(mapping, Metadata + "ITableMappingBase", "TypeBase", required: false)
                    ?? Get(mapping, Metadata + "ITableMapping", "EntityType")!))
                .Distinct().Order(StringComparer.Ordinal).ToArray()) ?? []);
            facts.Tables.Add(tableFacts);
        }
        foreach (var entityType in Convention(() => Items(CallDeclared(model, Metadata + "IReadOnlyModel", "GetEntityTypes")).ToArray()) ?? [])
        {
            var described = EntityType(entityType);
            facts.EntityTypes[described.Name] = described;
        }
        return facts;
    }

    /// <summary>
    /// A convention fact: what `read` reads, or null when this EF Core doesn't have it or reading it fails. A convention
    /// fact never fails the schema, and isn't part of what the built-in draws.
    /// </summary>
    private static T? Convention<T>(Func<T?> read)
    {
        try { return read(); }
        catch (Exception) { return default; }
    }

    /// <summary>Calls the parameterless method `method` that the interface `interfaceName` of `target`, or a base of it, declares.</summary>
    private static object? CallDeclared(object target, string interfaceName, string method)
    {
        var declaring = target.GetType().GetInterfaces().FirstOrDefault(item => item.FullName == interfaceName)
            ?? throw new InvalidOperationException($"{target.GetType()} does not implement {interfaceName}");
        var member = new[] { declaring }.Concat(declaring.GetInterfaces())
            .Select(item => item.GetMethod(method, BindingFlags.Public | BindingFlags.Instance | BindingFlags.DeclaredOnly, Type.EmptyTypes))
            .FirstOrDefault(item => item is not null)
            ?? throw new InvalidOperationException($"{interfaceName} does not declare {method}()");
        return Invoke(() => member.Invoke(target, null));
    }

    /// <summary>
    /// The keys of the annotations EF Core holds on `item` (`HasAnnotation`), sorted: never their values, which an
    /// application can set from its configuration.
    /// </summary>
    private static string[] AnnotationKeys(object item) =>
        [.. (Convention(() => Items(CallDeclared(item, "Microsoft.EntityFrameworkCore.Infrastructure.IReadOnlyAnnotatable", "GetAnnotations")).ToArray()) ?? [])
            .Select(annotation => Convention(() => (string?)Get(annotation, "Microsoft.EntityFrameworkCore.Infrastructure.IAnnotation", "Name")))
            .OfType<string>().Distinct().Order(StringComparer.Ordinal)];

    /// <summary>The facts of the property a column maps: whose it is, its CLR type, whether it is a shadow property, its value converter, its attributes and annotation keys.</summary>
    private static PropertyFacts PropertyMapping(object property)
    {
        var declaring = Convention(() => Get(property, Metadata + "IReadOnlyPropertyBase", "DeclaringType"))
            ?? Convention(() => Get(property, Metadata + "IReadOnlyProperty", "DeclaringEntityType"));
        var member = Convention(() => (MemberInfo?)Get(property, Metadata + "IReadOnlyPropertyBase", "PropertyInfo"))
            ?? Convention(() => (MemberInfo?)Get(property, Metadata + "IReadOnlyPropertyBase", "FieldInfo"));
        var clrType = Convention(() => (Type?)Get(property, Metadata + "IReadOnlyPropertyBase", "ClrType"));
        var converter = Convention(() => CallDeclared(property, Metadata + "IReadOnlyProperty", "GetValueConverter"));
        var provider = Convention(() => (Type?)CallDeclared(property, Metadata + "IReadOnlyProperty", "GetProviderClrType"))
            ?? (converter is null ? null : Convention(() => (Type?)converter.GetType().GetProperty("ProviderClrType")?.GetValue(converter)));
        return new(
            declaring is null ? "" : EfName(declaring),
            EfName(property),
            clrType is null ? null : TypeId(clrType),
            member is null,
            converter is null ? null : TypeId(converter.GetType()),
            provider is null ? null : TypeId(provider),
            member is null ? [] : Attributes(member),
            AnnotationKeys(property));
    }

    /// <summary>The name EF Core gives a property or type.</summary>
    private static string EfName(object item) =>
        Convention(() => (string?)Get(item, Metadata + "IReadOnlyPropertyBase", "Name", required: false))
        ?? Convention(() => (string?)Get(item, Metadata + "IReadOnlyTypeBase", "Name", required: false))
        ?? "";

    /// <summary>
    /// The facts of an entity type: its CLR type, its base, its discriminator property, its owner, whether it has a query
    /// filter, and its annotation keys. Like every convention fact, they are structural: names and types, never a value
    /// an application can set from its configuration, environment or secrets (an annotation's value, a discriminator
    /// value, the constants a query filter captures). Attribute arguments are compile-time constants of the source.
    /// </summary>
    private static EntityTypeFacts EntityType(object entityType)
    {
        const string ReadOnly = Metadata + "IReadOnlyEntityType";
        var clrType = Convention(() => (Type?)Get(entityType, Metadata + "IReadOnlyTypeBase", "ClrType"));
        var baseType = Convention(() => Get(entityType, ReadOnly, "BaseType"));
        var ownership = Convention(() => CallDeclared(entityType, ReadOnly, "FindOwnership"));
        OwnershipFacts? owner = null;
        if (ownership is not null)
        {
            var principal = Convention(() => Get(ownership, Metadata + "IReadOnlyForeignKey", "PrincipalEntityType"));
            var navigation = Convention(() => Get(ownership, Metadata + "IReadOnlyForeignKey", "PrincipalToDependent"));
            owner = new(principal is null ? null : EfName(principal), navigation is null ? null : EfName(navigation));
        }
        var filter = Convention(() => CallDeclared(entityType, ReadOnly, "GetQueryFilter"));
        return new(
            EfName(entityType),
            clrType is null || clrType == typeof(Dictionary<string, object>) ? null : TypeId(clrType),
            clrType is null ? null : Convention(() => Describe(clrType)),
            baseType is null ? null : EfName(baseType),
            Convention(() => (string?)CallDeclared(entityType, ReadOnly, "GetDiscriminatorPropertyName")),
            Convention(() => CallDeclared(entityType, ReadOnly, "IsOwned")) is true,
            owner,
            filter is not null,
            AnnotationKeys(entityType));
    }
}

/// <summary>
/// The facts of a relational model (`efcore-schema`): each table with its columns, keys, indexes, check constraints and
/// foreign keys as EF Core maps them, the properties each column maps, and each entity type. The extractor's passes
/// (`packages/extractors/efcore`) draw the schema from them, so a team composes its own conventions on top without
/// reading the application again.
/// </summary>
internal sealed class SchemaFacts
{
    public List<TableFacts> Tables { get; } = [];
    public SortedDictionary<string, EntityTypeFacts> EntityTypes { get; } = new(StringComparer.Ordinal);
}

internal sealed record TableFacts(string Name, string? Schema, object? Comment)
{
    public List<ColumnFacts> Columns { get; } = [];
    public List<KeyFacts> Keys { get; } = [];
    public List<IndexFacts> Indexes { get; } = [];
    public List<CheckFacts> Checks { get; } = [];
    public List<ForeignKeyFacts> ForeignKeys { get; } = [];
    public List<string> EntityTypes { get; } = [];
}

/// <summary>A column: the data the built-in draws, and the properties it maps.</summary>
internal sealed record ColumnFacts(string Name, Dictionary<string, object?> Data, PropertyFacts[] Mappings);

internal sealed record PropertyFacts(string EntityType, string Property, string? ClrType, bool Shadow, string? Converter, string? ProviderClrType, AttributeFacts[] Attributes, string[] Annotations);

internal sealed record KeyFacts(string Name, string[] Columns, bool Primary);

internal sealed record IndexFacts(string Name, string[] Columns, object? Unique, object? Filter, object? Descending);

internal sealed record CheckFacts(string Name, object? Sql);

internal sealed record TableName(string Name, string? Schema);

internal sealed record ForeignKeyFacts(string Name, string[] Columns, TableName PrincipalTable, string[] PrincipalColumns, string OnDelete);

internal sealed record OwnershipFacts(string? Owner, string? Navigation);

internal sealed record EntityTypeFacts(string Name, string? ClrType, TypeFacts? Type, string? BaseType, string? DiscriminatorProperty, bool Owned, OwnershipFacts? Ownership, bool QueryFilter, string[] Annotations);
