namespace Catalogs.AppHost.Configuration;

internal static class ServiceCatalog
{
    extension(Service service)
    {
        internal string Name => service.Entry.Name;

        internal bool SendsMail => service.Entry.SendsMail;

        private (string Name, bool SendsMail) Entry => service switch
        {
            Service.Api => ("api", true),
            Service.Identity => ("identity", true)
        };
    }
}
