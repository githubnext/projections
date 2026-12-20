using GitHubNext.Projections.Extractors.Dotnet;

namespace GitHubNext.Projections.Extractors.EfCore;

/// <summary>
/// An application's EF Core model, as the .NET helper read it from the application's own EF Core: the relational model
/// (<see cref="Tables"/> and what they hold) and the entity model behind it (<see cref="EntityTypes"/>), linked by ID. A
/// stage reads it from <see cref="SchemaContext.Model"/>; its types are this extractor's public API.
/// </summary>
public sealed class SchemaModel
{
    /// <summary>The tables, by ID order.</summary>
    public IReadOnlyList<Table> Tables { get; init; } = [];

    /// <summary>Every table's columns.</summary>
    public IReadOnlyList<Column> Columns { get; init; } = [];

    /// <summary>Every table's primary and unique keys.</summary>
    public IReadOnlyList<Key> Keys { get; init; } = [];

    /// <summary>Every table's indexes.</summary>
    public IReadOnlyList<TableIndex> Indexes { get; init; } = [];

    /// <summary>Every table's check constraints.</summary>
    public IReadOnlyList<CheckConstraint> CheckConstraints { get; init; } = [];

    /// <summary>Every table's foreign keys.</summary>
    public IReadOnlyList<ForeignKey> ForeignKeys { get; init; } = [];

    /// <summary>The entity types, each with the tables it maps to.</summary>
    public IReadOnlyList<EntityType> EntityTypes { get; init; } = [];

    /// <summary>Every entity type's properties, each with the columns it maps to.</summary>
    public IReadOnlyList<EntityProperty> Properties { get; init; } = [];

    /// <summary>The table with <paramref name="id"/>, or null.</summary>
    public Table? Table(string id) => Tables.FirstOrDefault(table => table.Id == id);

    /// <summary>The column with <paramref name="id"/>, or null.</summary>
    public Column? Column(string id) => Columns.FirstOrDefault(column => column.Id == id);

    /// <summary>The entity type with <paramref name="id"/>, or null.</summary>
    public EntityType? EntityType(string id) => EntityTypes.FirstOrDefault(entity => entity.Id == id);

    /// <summary>The model the helper's facts describe, in the order it wrote them.</summary>
    internal static SchemaModel Of(Facts facts) => new()
    {
        Tables = [.. facts.OfKind<EfCoreTable>().Select(table => new Table(table.Id!, table.Name, table.Schema, table.Comment))],
        Columns =
        [
            .. facts.OfKind<EfCoreColumn>().Select(column => new Column(column.Id!, column.Table, column.Name, column.StoreType)
            {
                Nullable = column.Nullable,
                MaxLength = column.MaxLength,
                Precision = column.Precision,
                Scale = column.Scale,
                Unicode = column.Unicode,
                FixedLength = column.FixedLength,
                DefaultValue = column.DefaultValue,
                DefaultValueSql = column.DefaultValueSql,
                ComputedColumnSql = column.ComputedColumnSql,
                Stored = column.Stored,
                Collation = column.Collation,
                Comment = column.Comment,
                ValueGeneration = column.ValueGeneration,
            }),
        ],
        Keys = [.. facts.OfKind<EfCoreKey>().Select(key => new Key(key.Id!, key.Table, key.Name, key.Primary, key.Columns))],
        Indexes =
        [
            .. facts.OfKind<EfCoreIndex>().Select(index => new TableIndex(index.Id!, index.Table, index.Name, index.Columns, index.Unique)
            {
                Filter = index.Filter,
                Descending = index.Descending,
            }),
        ],
        CheckConstraints = [.. facts.OfKind<EfCoreCheckConstraint>().Select(check => new CheckConstraint(check.Id!, check.Table, check.Name, check.Sql))],
        ForeignKeys =
        [
            .. facts.OfKind<EfCoreForeignKey>().Select(key =>
                new ForeignKey(key.Id!, key.Table, key.Name, key.PrincipalTable, key.Columns, key.PrincipalColumns, key.OnDelete)),
        ],
        EntityTypes = [.. facts.OfKind<EfCoreEntity>().Select(entity => new EntityType(entity.Id!, entity.Name, entity.ClrType, entity.Tables))],
        Properties =
        [
            .. facts.OfKind<EfCoreProperty>().Select(property =>
                new EntityProperty(property.Id!, property.Entity, property.Name, property.ClrType, property.Columns)),
        ],
    };
}

/// <summary>A table of the relational model: its ID (<c>table:</c> and its schema and name as JSON), name, schema and comment.</summary>
/// <param name="Id">Its ID.</param>
/// <param name="Name">Its name in the database.</param>
/// <param name="Schema">Its schema, when it has one.</param>
/// <param name="Comment">Its comment, when it has one.</param>
public sealed record Table(string Id, string Name, string? Schema = null, string? Comment = null);

/// <summary>A column of a table: its ID (its table's, <c>:column:</c> and its name as JSON), table, name and store type, and its facets.</summary>
/// <param name="Id">Its ID.</param>
/// <param name="Table">Its table's ID.</param>
/// <param name="Name">Its name in the database.</param>
/// <param name="StoreType">Its type, as the database names it (<c>decimal(18,2)</c>).</param>
public sealed record Column(string Id, string Table, string Name, string StoreType)
{
    /// <summary>Whether it takes null.</summary>
    public bool Nullable { get; init; }

    /// <summary>Its maximum length, when it has one.</summary>
    public long? MaxLength { get; init; }

    /// <summary>Its precision, when it has one.</summary>
    public long? Precision { get; init; }

    /// <summary>Its scale, when it has one.</summary>
    public long? Scale { get; init; }

    /// <summary>Whether it holds Unicode text, when EF Core says.</summary>
    public bool? Unicode { get; init; }

    /// <summary>Whether its length is fixed, when EF Core says.</summary>
    public bool? FixedLength { get; init; }

    /// <summary>Its default value, as invariant text, when it has one.</summary>
    public string? DefaultValue { get; init; }

    /// <summary>The SQL of its default value, when it has one.</summary>
    public string? DefaultValueSql { get; init; }

    /// <summary>The SQL that computes it, when it is computed.</summary>
    public string? ComputedColumnSql { get; init; }

    /// <summary>Whether a computed column is stored, when EF Core says.</summary>
    public bool? Stored { get; init; }

    /// <summary>Its collation, when it has one.</summary>
    public string? Collation { get; init; }

    /// <summary>Its comment, when it has one.</summary>
    public string? Comment { get; init; }

    /// <summary>How the properties mapped to it generate values (<c>OnAdd</c>, <c>Never</c>), in ordinal order.</summary>
    public IReadOnlyList<string> ValueGeneration { get; init; } = [];
}

/// <summary>A primary or unique key of a table, and the columns it covers, by name, in order.</summary>
/// <param name="Id">Its ID: its table's, <c>:key:</c> and its name as JSON.</param>
/// <param name="Table">Its table's ID.</param>
/// <param name="Name">Its name in the database.</param>
/// <param name="Primary">Whether it is the table's primary key.</param>
/// <param name="Columns">The columns it covers, by name, in order.</param>
public sealed record Key(string Id, string Table, string Name, bool Primary, IReadOnlyList<string> Columns);

/// <summary>An index of a table, and the columns it covers, by name, in order.</summary>
/// <param name="Id">Its ID: its table's, <c>:index:</c> and its name as JSON.</param>
/// <param name="Table">Its table's ID.</param>
/// <param name="Name">Its name in the database.</param>
/// <param name="Columns">The columns it covers, by name, in order.</param>
/// <param name="Unique">Whether it is unique.</param>
public sealed record TableIndex(string Id, string Table, string Name, IReadOnlyList<string> Columns, bool Unique)
{
    /// <summary>Its filter's SQL, when it is filtered.</summary>
    public string? Filter { get; init; }

    /// <summary>Each column's sort order, descending or not, when any is descending.</summary>
    public IReadOnlyList<bool>? Descending { get; init; }
}

/// <summary>A check constraint of a table.</summary>
/// <param name="Id">Its ID: its table's, <c>:check:</c> and its name as JSON.</param>
/// <param name="Table">Its table's ID.</param>
/// <param name="Name">Its name in the database.</param>
/// <param name="Sql">Its SQL, when EF Core has it.</param>
public sealed record CheckConstraint(string Id, string Table, string Name, string? Sql = null);

/// <summary>A foreign key of a table, which refers to another.</summary>
/// <param name="Id">Its ID: its table's, <c>:foreign-key:</c> and its name as JSON.</param>
/// <param name="Table">The ID of the table it belongs to.</param>
/// <param name="Name">Its name in the database.</param>
/// <param name="PrincipalTable">The ID of the table it refers to.</param>
/// <param name="Columns">Its columns, by name, in order.</param>
/// <param name="PrincipalColumns">The columns they refer to, by name, in order.</param>
/// <param name="OnDelete">What deleting a row it refers to does (<c>Cascade</c>), as EF Core names it.</param>
public sealed record ForeignKey(
    string Id,
    string Table,
    string Name,
    string PrincipalTable,
    IReadOnlyList<string> Columns,
    IReadOnlyList<string> PrincipalColumns,
    string OnDelete);

/// <summary>An entity type of the model, and the tables it maps to.</summary>
/// <param name="Id">Its ID: <c>entity:</c> and its name in the model.</param>
/// <param name="Name">Its name in the model, which a shared-type entity's CLR type wouldn't make unique.</param>
/// <param name="ClrType">Its CLR type, by its full name.</param>
/// <param name="Tables">The IDs of the tables it maps to, in ID order: more than one when it is split or inherits a table.</param>
public sealed record EntityType(string Id, string Name, string ClrType, IReadOnlyList<string> Tables);

/// <summary>A property of an entity type, and the columns it maps to.</summary>
/// <param name="Id">Its ID: <c>property:</c> and its entity type's name and its own as JSON.</param>
/// <param name="EntityType">Its entity type's ID.</param>
/// <param name="Name">Its name.</param>
/// <param name="ClrType">Its CLR type, by its full name.</param>
/// <param name="Columns">The IDs of the columns it maps to, in ID order: one per table its entity type maps to.</param>
public sealed record EntityProperty(string Id, string EntityType, string Name, string ClrType, IReadOnlyList<string> Columns);
