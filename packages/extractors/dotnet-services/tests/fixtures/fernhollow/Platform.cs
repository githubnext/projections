using System.Reflection;
using Microsoft.Extensions.DependencyInjection;

// Fernhollow's platform: the house conventions its services are registered by.
namespace Fernhollow.Platform;

/// <summary>The module a class belongs to, which assembly scanning reads.</summary>
[AttributeUsage(AttributeTargets.Class)]
public sealed class ModuleAttribute(string name) : Attribute
{
    public string Name => name;
}

public interface IMessageHandler<TMessage> { }
public interface IChannel { }
public sealed class Channel : IChannel { }
public interface IClock { }

/// <summary>Creates the platform's typed clients over the shared channel.</summary>
public static class ClientFactory
{
    public static TClient Create<TClient>(IChannel channel) where TClient : class =>
        (TClient)Activator.CreateInstance(typeof(TClient), channel)!;
}

public static class FernhollowServiceCollectionExtensions
{
    /// <summary>Registers every message handler in <paramref name="assembly"/>, the way Scrutor's scanning does.</summary>
    public static IServiceCollection AddFernhollowHandlers(this IServiceCollection services, Assembly assembly)
    {
        foreach (var type in assembly.GetTypes().Where(type => type is { IsClass: true, IsAbstract: false }).OrderBy(type => type.FullName))
        {
            foreach (var handler in type.GetInterfaces().Where(item => item.IsGenericType && item.GetGenericTypeDefinition() == typeof(IMessageHandler<>)))
                services.AddScoped(handler, type);
        }
        return services;
    }

    /// <summary>Registers a typed client, which its factory creates over the shared channel.</summary>
    public static IServiceCollection AddFernhollowClient<TClient>(this IServiceCollection services) where TClient : class =>
        services.AddSingleton(provider => ClientFactory.Create<TClient>(provider.GetRequiredService<IChannel>()));
}
