public static class ConnectorExtensions
{
    public static IResourceBuilder<ProjectResource>? AddConnector(this IDistributedApplicationBuilder builder)
    {
        if (!builder.Configuration.GetValue<bool>("Connector"))
        {
            return null;
        }
        return builder.AddProject<Projects.Connector>("connector");
    }
}
