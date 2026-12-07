using Catalogs.AppHost.Resources;

var builder = DistributedApplication.CreateBuilder(args);

var tools = builder.AddResource(new GroupResource("tools"));
var servers = builder.AddResource(new GroupResource("services"));

var password = builder.AddParameter("postgres-password", secret: true);
var vault = builder.AddPostgres("postgres", password: password)
    .AddDatabase("postgres-vault");
var mail = builder.AddContainer("mail", "mailhog/mailhog");

var api = builder.AddProject<Projects.Api>("api")
    .WithReference(vault)
    .WaitFor(vault)
    .WithReference(mail)
    .WithParentRelationship(servers);
builder.AddProject<Projects.Identity>("identity")
    .WithReference(vault)
    .WaitFor(vault)
    .WithReference(mail)
    .WithParentRelationship(servers);

builder.AddResource(new SeederResource("seeder")).WithParentRelationship(tools);
builder.AddProject<Projects.Web>("web").WithReference(api);

builder.Build().Run();
