namespace Shop.AppHost.Resources;

/// <summary>Azure Storage, run as an emulator, and the script that creates its containers.</summary>
internal static class StorageResource
{
    extension(IDistributedApplicationBuilder builder)
    {
        internal IResourceBuilder<AzureStorageResource> ConfigureStorage(IResourceBuilder<ResourceGroup> group)
        {
            var storage = builder
                .AddAzureStorage("storage")
                .RunAsEmulator(emulator =>
                {
                    emulator.WithLifetime(ContainerLifetime.Persistent);
                    if (builder.Settings.Storage.KeepData)
                    {
                        emulator.WithDataVolume();
                    }
                });

            builder
                .AddExecutable("storage-setup", "pwsh", "../scripts", "-File", "storage-setup.ps1")
                .WaitFor(storage)
                .WithParentRelationship(group);
            return storage;
        }
    }
}
