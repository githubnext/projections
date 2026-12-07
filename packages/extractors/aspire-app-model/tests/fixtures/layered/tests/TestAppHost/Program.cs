var builder = DistributedApplication.CreateBuilder(args);
builder.AddProject<Projects.Web>("web-under-test");
builder.Build().Run();
