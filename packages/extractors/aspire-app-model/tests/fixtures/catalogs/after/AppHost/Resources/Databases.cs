using Catalogs.AppHost.Configuration;

namespace Catalogs.AppHost.Resources;

internal static class Databases
{
    private const string _suffix = "-vault";

    extension(IDistributedApplicationBuilder builder)
    {
        internal IResourceBuilder<PostgresDatabaseResource> ConfigureDatabase()
        {
            var engine = Engine.Postgres;
            var password = builder.AddParameter(engine.PasswordParameterName!, secret: true);
            return builder
                .AddPostgres(engine.Name, password: password)
                .AddDatabase(DatabaseName(engine));
        }
    }

    private static string DatabaseName(Engine engine) => engine.Name + _suffix;
}
