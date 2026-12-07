namespace Catalogs.AppHost.Configuration;

internal enum Engine
{
    Postgres,
    Sqlite
}

internal static class EngineCatalog
{
    extension(Engine engine)
    {
        internal string Name => engine switch
        {
            Engine.Postgres => "postgres",
            _ => "sqlite"
        };

        internal string PasswordParameterName => engine.Name + "-password";
    }
}
