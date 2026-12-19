using System.Text.Json;
using Microsoft.CodeAnalysis;
using static Projections.Dotnet.Program;

namespace Projections.Dotnet;

/// <summary>
/// The public API of one C# project, read from a Roslyn compilation that replays the
/// exact compiler arguments of the project's own successful build. Roslyn is the
/// SDK's (see <see cref="Toolchain.UseRoslyn"/>); this class is the only one that uses it.
/// </summary>
internal static partial class PublicApi
{
    private static bool Exported(ISymbol symbol) =>
        symbol.DeclaredAccessibility is Accessibility.Public or Accessibility.Protected or Accessibility.ProtectedOrInternal;

    /// <summary>
    /// A member the compiler generates for a record (<c>Equals</c>, <c>GetHashCode</c>, <c>ToString</c>,
    /// <c>==</c>, <c>!=</c>, <c>Deconstruct</c>, <c>&lt;Clone&gt;$</c>, <c>PrintMembers</c>,
    /// <c>EqualityContract</c> and the copy constructor): the record declaration implies them, so they
    /// aren't listed as API anyone wrote, but its type's contract names them (<see cref="Generated"/>).
    /// Its implicit parameterless constructor is listed, as a class's is: callers name it. So are the
    /// members it writes by hand.
    /// </summary>
    private static bool RecordGenerated(ISymbol member) =>
        member.ContainingType.IsRecord && member.IsImplicitlyDeclared
        && member is not IMethodSymbol { MethodKind: MethodKind.Constructor, Parameters.Length: 0 };

    /// <summary>A type's member that is API: exported, and a kind of member a caller can name.</summary>
    private static bool Listed(ISymbol member) =>
        Exported(member)
        && member is IPropertySymbol or IFieldSymbol or IEventSymbol
            or IMethodSymbol { MethodKind: MethodKind.Ordinary or MethodKind.Constructor or MethodKind.UserDefinedOperator or MethodKind.Conversion or MethodKind.Destructor };

    /// <summary>
    /// The members the compiler generated for a record, in ID order, each as a declaration would be: its ID, kind,
    /// a label of its name and parameter types (<c>Deconstruct(out int, out string)</c>, without nullable
    /// annotations, which only produce warnings) and its contract. Compatibility judges them as it does declarations,
    /// so a generated member that goes (a positional record's <c>Deconstruct</c>) still breaks its callers, and one
    /// the record now writes by hand, or no longer does, is compared with what it replaced.
    /// </summary>
    private static object[] Generated(INamedTypeSymbol type) =>
        type.GetMembers().Where(member => Listed(member) && RecordGenerated(member))
            .Select(member => (Id: SymbolId(member), Member: member))
            .OrderBy(member => member.Id, StringComparer.Ordinal)
            .Select(member => (object)new Dictionary<string, object?>
            {
                ["id"] = member.Id,
                ["kind"] = member.Member.Kind.ToString().ToLowerInvariant(),
                ["label"] = GeneratedLabel(member.Member),
                ["data"] = new Dictionary<string, object?> { ["contract"] = Contract(member.Member) },
            })
            .ToArray();

    /// <summary>A generated member's name, and a method's parameter types as compatibility compares them.</summary>
    private static string GeneratedLabel(ISymbol member) => member switch
    {
        IMethodSymbol { MethodKind: MethodKind.Constructor } constructor =>
            $"{constructor.ContainingType.Name}({string.Join(", ", constructor.Parameters.Select(GeneratedParameter))})",
        IMethodSymbol method => $"{method.Name}({string.Join(", ", method.Parameters.Select(GeneratedParameter))})",
        _ => member.Name,
    };

    private static string GeneratedParameter(IParameterSymbol parameter) => parameter.RefKind switch
    {
        RefKind.Out => $"out {ContractType(parameter.Type)}",
        RefKind.Ref => $"ref {ContractType(parameter.Type)}",
        RefKind.In => $"in {ContractType(parameter.Type)}",
        _ => ContractType(parameter.Type),
    };

    private static string SymbolId(ISymbol symbol)
    {
        var documentationId = symbol.GetDocumentationCommentId()
            ?? throw new InvalidOperationException($"Symbol has no semantic ID: {Code(symbol.ToString()!)}");
        var id = $"api:{symbol.ContainingAssembly.Identity.Name}:{documentationId}";
        // Roslyn leaves a function pointer's slot empty in a documentation ID.
        // Include its position and contract type even for a lone overload, so adding
        // another overload or reordering declarations never renames the first.
        if (symbol is IMethodSymbol method)
        {
            foreach (var parameter in method.Parameters)
            {
                if (parameter.Type is IFunctionPointerTypeSymbol pointer)
                    id += FormattableString.Invariant($"|fp{parameter.Ordinal}:{Uri.EscapeDataString(ContractType(pointer))}");
            }
        }
        return id;
    }

    public static Graph Collect(string root, JsonElement options, ProjectBuild build)
    {
        var compilation = Compile(build);
        var graph = new Graph("api/v0");
        var assemblyId = $"api:{compilation.AssemblyName}";
        graph.Add(assemblyId, "assembly", compilation.AssemblyName!, new() { ["signature"] = $"assembly {compilation.AssemblyName}" });
        void VisitType(INamedTypeSymbol type, string parent)
        {
            if (!Exported(type)) return;
            var id = SymbolId(type);
            AddSymbol(type, id, "type", parent);
            foreach (var member in type.GetMembers())
            {
                if (member is INamedTypeSymbol nested) { VisitType(nested, id); continue; }
                if (!Listed(member) || RecordGenerated(member)) continue;
                AddSymbol(member, SymbolId(member), member.Kind.ToString().ToLowerInvariant(), id);
            }
        }
        void AddSymbol(ISymbol symbol, string id, string kind, string parent)
        {
            var data = new Dictionary<string, object?> { ["signature"] = Signature(symbol), ["contract"] = Contract(symbol) };
            var node = graph.Add(id, kind, symbol.MetadataName, data);
            node.Evidence = symbol.Locations.Where(location => location.IsInSource).Select(location =>
            {
                var span = location.GetLineSpan();
                return new Evidence("source", EvidencePath(root, span.Path), new(span.StartLinePosition.Line + 1, span.StartLinePosition.Character + 1));
            }).ToArray();
            graph.Link("contains", parent, id);
        }
        void VisitNamespace(INamespaceSymbol ns)
        {
            foreach (var type in ns.GetTypeMembers()) VisitType(type, assemblyId);
            foreach (var child in ns.GetNamespaceMembers()) VisitNamespace(child);
        }
        VisitNamespace(compilation.Assembly.GlobalNamespace);
        graph.Metadata["project"] = Option(options, "project");
        graph.Metadata["ecosystem"] = "dotnet";
        return graph;
    }

    /// <summary>Repository-relative evidence; generated sources keep their generator-relative path.</summary>
    private static string EvidencePath(string root, string path) =>
        (Path.IsPathRooted(path) ? Path.GetRelativePath(root, path) : path).Replace('\\', '/');
}
