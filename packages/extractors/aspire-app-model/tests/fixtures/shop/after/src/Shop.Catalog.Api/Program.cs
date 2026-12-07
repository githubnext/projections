// A service, not an AppHost: its builder is a web application's.
var builder = WebApplication.CreateBuilder(args);
builder.AddNpgsqlDbContext<CatalogContext>("catalogdb");
builder.AddRedisClient("cache");

var app = builder.Build();
app.MapGet("/items", () => Array.Empty<string>());
app.Run();
