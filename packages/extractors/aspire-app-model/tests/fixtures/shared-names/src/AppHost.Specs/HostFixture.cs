namespace Shop.AppHost.Specs;

public class HostFixture
{
    private IResourceBuilder<RedisResource>? _cache;

    public void Initialize()
    {
        var builder = DistributedApplication.CreateBuilder();
        _cache = builder.AddRedis("fixture-cache");
        builder.AddPostgres("fixture-postgres");
    }
}
