namespace Shop.Integration;

public sealed class IntegrationFixture
{
    public async Task InitializeAsync()
    {
        var builder = DistributedApplication.CreateBuilder(new DistributedApplicationOptions());
        builder.AddRabbitMQ("integration-broker");
        await Task.CompletedTask;
    }
}
