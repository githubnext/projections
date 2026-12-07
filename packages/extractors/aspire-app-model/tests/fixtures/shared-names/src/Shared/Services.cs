namespace Shop.Shared;

public static class Services
{
    private const string Prefix = "shop";

    public const string WebApi = "webapi";
    public const string WebFrontend = "webfrontend";
    public const string Messaging = Prefix + "-bus";
    public const string Worker = Prefix + "-worker";
    public const string DatabaseServer = Prefix + "-postgres", Database = Prefix + "db";
}
