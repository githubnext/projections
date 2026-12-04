using Microsoft.EntityFrameworkCore;
using MinimalHost;
using Serilog;

try
{
    var builder = WebApplication.CreateBuilder(args);
    // Logging configured from appsettings.json, as the ardalis/CleanArchitecture templates do: with no Serilog:Using,
    // ReadFrom.Configuration finds its sinks through the application's dependency context.
    builder.Logging.AddSerilog(new LoggerConfiguration().ReadFrom.Configuration(builder.Configuration).CreateLogger());
    builder.Services.AddSingleton<IGreeter, Greeter>();
    builder.Services.AddDbContext<ShopContext>(options => options.UseSqlite("Data Source=:memory:"));
    var app = builder.Build();
    app.MapGet("/", () => "hello");
    File.WriteAllText("started.txt", "The host must never start.");
    app.Run();
}
catch (Exception error)
{
    // A catch-all startup handler, as many applications log fatal startup errors.
    Console.WriteLine($"Startup stopped: {error.GetType().Name}");
}
