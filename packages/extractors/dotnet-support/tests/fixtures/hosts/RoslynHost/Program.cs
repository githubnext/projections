using Microsoft.CodeAnalysis;
using Microsoft.CodeAnalysis.CSharp;
using Microsoft.EntityFrameworkCore;
using RoslynHost;

var builder = WebApplication.CreateBuilder(args);
builder.Services.AddSingleton(CSharpParseOptions.Default);
builder.Services.AddSingleton<IAnalyzer, Analyzer>();
// Registers the syntax walkers of every loaded assembly, as assembly-scanning registration libraries do. Every loaded
// assembly includes the Projections helper's own, whose types reference Roslyn too.
foreach (var walker in AppDomain.CurrentDomain.GetAssemblies().SelectMany(assembly => assembly.GetTypes())
    .Where(type => type is { IsPublic: true, IsAbstract: false } && type.GetConstructor(Type.EmptyTypes) is not null && typeof(CSharpSyntaxWalker).IsAssignableFrom(type)))
    builder.Services.AddTransient(walker);
builder.Services.AddDbContext<SnippetContext>(options => options.UseSqlite("Data Source=:memory:"));
var app = builder.Build();
app.MapGet("/", (IAnalyzer analyzer) => analyzer.Parse("class C { }").GetRoot().DescendantNodes().Count());
File.WriteAllText("started.txt", "The host must never start.");
app.Run();

namespace RoslynHost
{
    /// <summary>A service whose public API is Roslyn's, which only the application's packages provide.</summary>
    public interface IAnalyzer
    {
        SyntaxTree Parse(string text);
    }

    public sealed class Analyzer(CSharpParseOptions options) : IAnalyzer
    {
        public SyntaxTree Parse(string text) => CSharpSyntaxTree.ParseText(text, options);
    }

    public sealed class Counter : CSharpSyntaxWalker
    {
        public int Nodes { get; private set; }

        public override void Visit(SyntaxNode? node)
        {
            Nodes++;
            base.Visit(node);
        }
    }

    public sealed class Snippet
    {
        public int Id { get; set; }
        public string Text { get; set; } = "";
    }

    public sealed class SnippetContext(DbContextOptions<SnippetContext> options) : DbContext(options)
    {
        protected override void OnModelCreating(ModelBuilder model) => model.Entity<Snippet>().ToTable("snippets");
    }
}
