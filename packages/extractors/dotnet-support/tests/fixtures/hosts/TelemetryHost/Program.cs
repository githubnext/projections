using System.Diagnostics;
using System.Text.Json;
using Microsoft.EntityFrameworkCore;
using OpenTelemetry.Trace;
using TelemetryHost;

var builder = WebApplication.CreateBuilder(args);
builder.Services.AddOpenTelemetry().WithTracing(tracing => tracing.AddSource(Telemetry.Source.Name));
builder.Services.AddSingleton<IGreeter, Greeter>();
builder.Services.AddDbContext<TraceContext>(options => options.UseSqlite("Data Source=:memory:"));
var app = builder.Build();
app.MapGet("/", () => "hello");
File.WriteAllText("started.txt", "The host must never start.");
app.Run();

namespace TelemetryHost
{
    /// <summary>The application's own ActivitySource, from the System.Diagnostics.DiagnosticSource its packages require.</summary>
    public static class Telemetry
    {
        public static readonly ActivitySource Source = new("TelemetryHost");
    }

    /// <summary>An explicit adapter, reading the request with the application's own System.Text.Json.</summary>
    public static class Adapter
    {
        public static IServiceCollection Services(JsonElement input)
        {
            var services = new ServiceCollection();
            if (input.GetProperty("projection").GetProperty("definition").GetProperty("inputs").GetProperty("greeter").GetString() == "registered")
                services.AddSingleton<IGreeter, Greeter>();
            return services;
        }
    }

    public interface IGreeter { }
    public sealed class Greeter : IGreeter { }

    public sealed class Span
    {
        public int Id { get; set; }
        public string Name { get; set; } = "";
    }

    public sealed class TraceContext(DbContextOptions<TraceContext> options) : DbContext(options)
    {
        protected override void OnModelCreating(ModelBuilder model) => model.Entity<Span>().ToTable("spans");
    }
}
