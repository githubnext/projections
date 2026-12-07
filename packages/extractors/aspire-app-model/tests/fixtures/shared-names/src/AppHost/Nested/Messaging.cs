namespace Shop.Nested;

// Another project's helper of the same name, which the AppHost's calls don't run.
public static class OtherMessaging
{
    public static IResourceBuilder<KafkaServerResource> AddMessaging(this IDistributedApplicationBuilder builder)
        => builder.AddKafka("not-this-one");
}
