using ScanningHost;

var builder = WebApplication.CreateBuilder(args);
// Registers the plugins of every loaded assembly, as assembly-scanning registration libraries do. Every loaded assembly
// includes the Projections helper's own, and this application carries no Roslyn.
foreach (var plugin in AppDomain.CurrentDomain.GetAssemblies().SelectMany(assembly => assembly.GetTypes())
    .Where(type => type is { IsClass: true, IsAbstract: false } && typeof(IPlugin).IsAssignableFrom(type)))
    builder.Services.AddSingleton(typeof(IPlugin), plugin);
var app = builder.Build();
app.MapGet("/", (IEnumerable<IPlugin> plugins) => plugins.Count());
File.WriteAllText("started.txt", "The host must never start.");
app.Run();

namespace ScanningHost
{
    public interface IPlugin;

    public sealed class Greeting : IPlugin;
}
