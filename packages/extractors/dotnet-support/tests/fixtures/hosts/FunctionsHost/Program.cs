using FunctionsHost;
using Microsoft.Azure.Functions.Worker.Builder;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;

// The worker registers the IAutoConfigureStartup types its source generators add to the application, by reading
// every type of the entry assembly.
var builder = FunctionsApplication.CreateBuilder(args);
builder.Services.AddSingleton<IGreeter, Greeter>();
var host = builder.Build();
File.WriteAllText("started.txt", "The host must never start.");
host.Run();

namespace FunctionsHost
{
    public interface IGreeter
    {
        string Greet(string name);
    }

    public sealed class Greeter : IGreeter
    {
        public string Greet(string name) => $"Hello, {name}";
    }
}
