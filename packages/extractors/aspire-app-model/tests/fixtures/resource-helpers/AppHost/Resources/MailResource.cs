namespace Shop.AppHost.Resources;

/// <summary>A container that captures outgoing mail.</summary>
internal static class MailResource
{
    private const string _smtpEndpointName = "smtp";

    extension(IDistributedApplicationBuilder builder)
    {
        internal IResourceBuilder<ContainerResource> ConfigureMail()
        {
            return builder
                .AddContainer("mail", "shop/mailsink", "2.1")
                .WithEndpoint(port: 1025, name: _smtpEndpointName, targetPort: 1025)
                .WithHttpEndpoint(port: 1080, name: "web", targetPort: 1080);
        }
    }

    extension(IResourceBuilder<ContainerResource> mail)
    {
        internal EndpointReference SmtpEndpoint => mail.GetEndpoint(_smtpEndpointName);
    }
}
