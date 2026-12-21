using System.Globalization;
using System.Reflection;
using System.Runtime.Loader;
using System.Text.Json;
using static Projections.Dotnet.Program;

namespace Projections.Dotnet;

/// <summary>Reading the relational model (`efcore-schema`) of a DbContext or IModel, which <see cref="GatherSchema"/> gathers as facts.</summary>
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

    /// <summary>The relational model of a DbContext or IModel, once its EF Core is one `efcore-schema` reads.</summary>
    private static object RelationalModel(object value)
    {
        RequireSupportedEfCore(value);
        var model = Model(value);
        var relational = AppDomain.CurrentDomain.GetAssemblies().FirstOrDefault(item => item.GetName().Name == "Microsoft.EntityFrameworkCore.Relational")
            ?? AssemblyLoadContext.GetLoadContext(model.GetType().Assembly)!.LoadFromAssemblyName(new AssemblyName("Microsoft.EntityFrameworkCore.Relational"));
        var getRelationalModel = relational.GetType("Microsoft.EntityFrameworkCore.RelationalModelExtensions")?
            .GetMethods(BindingFlags.Public | BindingFlags.Static)
            .FirstOrDefault(method => method.Name == "GetRelationalModel" && method.GetParameters() is [{ ParameterType: var parameter }] && parameter.IsInstanceOfType(model))
            ?? throw new InvalidOperationException($"{relational.GetName()} does not provide GetRelationalModel; EF Core {OldestEfCore} or newer with a relational provider is required");
        return getRelationalModel.Invoke(null, [model])!;
    }

    /// <summary>A relational-model item's name.</summary>
    private static string Name(object item, string interfaceName) => (string)Get(item, Metadata + interfaceName, "Name")!;

    /// <summary>The names of a key's, index's or foreign key's columns, in order.</summary>
    private static string[] ColumnNames(object item, string interfaceName) =>
        Items(Get(item, Metadata + interfaceName, "Columns")).Select(column => Name(column, "IColumn")).ToArray();

    /// <summary>A table's ID: `table:` and its schema and name as JSON.</summary>
    private static string TableId(object table) =>
        $"table:{JsonSerializer.Serialize(new[] { (string?)Get(table, Metadata + "ITable", "Schema"), Name(table, "ITable") })}";

    /// <summary>A column's ID: its table's, `:column:` and its name as JSON.</summary>
    private static string ColumnId(object table, string name) => TableId(table) + ":column:" + JsonSerializer.Serialize(name);

    /// <summary>A column's default value as invariant text, or null.</summary>
    private static string? DefaultValue(object column) =>
        Get(column, Metadata + "IColumn", "DefaultValue") is { } value and not DBNull ? Convert.ToString(value, CultureInfo.InvariantCulture) : null;

    /// <summary>How the properties mapped to a column generate values, in ordinal order, each once.</summary>
    private static string[] ValueGeneration(object column) =>
        Items(Get(column, Metadata + "IColumn", "PropertyMappings"))
            .Select(mapping => Get(Get(mapping, Metadata + "IColumnMapping", "Property")!, Metadata + "IProperty", "ValueGenerated")!.ToString()!)
            .Distinct().Order(StringComparer.Ordinal).ToArray();
}
