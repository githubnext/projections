using Fernhollow.Platform;
using Microsoft.Extensions.DependencyInjection;

namespace Fernhollow.Billing
{
    public sealed record InvoiceIssued(string Number);

    [Module("Billing")]
    public sealed class InvoiceHandler(IChannel channel) : IMessageHandler<InvoiceIssued>
    {
        public IChannel Channel => channel;
    }
}

namespace Fernhollow.Shipping
{
    public sealed record ParcelDispatched(string Tracking);

    [Module("Shipping")]
    public sealed class ParcelHandler : IMessageHandler<ParcelDispatched>
    {
        public ParcelHandler(IChannel channel) { }
        // Called once the host's own provider supplies the clock, which the collection doesn't hold.
        public ParcelHandler(IChannel channel, IClock clock) { }
    }

    public sealed class LedgerClient(IChannel channel)
    {
        public IChannel Channel => channel;
    }
}

namespace Fernhollow
{
    public static class Composition
    {
        public static IServiceCollection Services()
        {
            var services = new ServiceCollection();
            services.AddSingleton<IChannel, Channel>();
            services.AddFernhollowHandlers(typeof(Composition).Assembly);
            services.AddFernhollowClient<Shipping.LedgerClient>();
            return services;
        }
    }
}
