//! What kind of resource each `Add*` method adds, from its name alone. An
//! integration this table doesn't name is a `resource`, with its method in
//! `data.method`, rather than a guess.

const PROJECTS: [&str; 3] = ["AddProject", "AddCSharpApp", "AddAzureFunctionsProject"];
const CONTAINERS: [&str; 2] = ["AddContainer", "AddDockerfile"];
const EXECUTABLES: [&str; 3] = ["AddExecutable", "AddDotnetTool", "AddDotnetCliTool"];
const PARAMETERS: [&str; 2] = ["AddParameter", "AddParameterFromConfiguration"];
const DATABASE_SERVERS: [&str; 17] = [
    "AddPostgres",
    "AddSqlServer",
    "AddMySql",
    "AddMongoDB",
    "AddOracle",
    "AddAzurePostgresFlexibleServer",
    "AddAzureSqlServer",
    "AddAzureCosmosDB",
    "AddMilvus",
    "AddQdrant",
    "AddElasticsearch",
    "AddRavenDB",
    "AddSurrealServer",
    "AddMariaDB",
    "AddCouchDB",
    "AddKurrentDB",
    "AddEventStore",
];
/// A database that is a file rather than a server's (SQLite's).
const DATABASES: [&str; 1] = ["AddSqlite"];
const CACHES: [&str; 6] = [
    "AddRedis",
    "AddGarnet",
    "AddValkey",
    "AddAzureRedis",
    "AddAzureManagedRedis",
    "AddMemcached",
];
const BROKERS: [&str; 7] = [
    "AddRabbitMQ",
    "AddKafka",
    "AddNats",
    "AddAzureServiceBus",
    "AddAzureEventHubs",
    "AddActiveMQ",
    "AddLavinMQ",
];
const STORAGE: [&str; 9] = [
    "AddAzureStorage",
    "AddBlobs",
    "AddTables",
    "AddQueues",
    "AddDataLake",
    "AddBlobContainer",
    "AddQueue",
    "AddMinioContainer",
    "AddSeaweedFS",
];

/// The entity kind of a resource an `Add*` method adds.
pub(crate) fn kind(method: &str) -> &'static str {
    let is = |list: &[&str]| list.contains(&method);
    if is(&PROJECTS) || method.ends_with("Project") {
        "project"
    } else if is(&CONTAINERS) {
        "container"
    } else if is(&EXECUTABLES) || method.ends_with("App") {
        "executable"
    } else if is(&PARAMETERS) {
        "parameter"
    } else if method == "AddConnectionString" {
        "connection-string"
    } else if method == "AddExternalService" {
        "external-service"
    } else if is(&DATABASE_SERVERS) {
        "database-server"
    } else if is(&DATABASES) || method.ends_with("Database") {
        "database"
    } else if is(&CACHES) {
        "cache"
    } else if is(&BROKERS) {
        "broker"
    } else if is(&STORAGE) {
        "storage"
    } else if method.ends_with("Queue") {
        "queue"
    } else if method.ends_with("Topic") || method.ends_with("Hub") {
        "topic"
    } else if method.ends_with("Subscription") || method.ends_with("ConsumerGroup") {
        "subscription"
    } else if method.ends_with("Environment") {
        "environment"
    } else {
        "resource"
    }
}

/// Whether `method` adds a resource: `Add` and a capital.
pub(crate) fn adds(method: &str) -> bool {
    method
        .strip_prefix("Add")
        .and_then(|rest| rest.chars().next())
        .is_some_and(char::is_uppercase)
}

/// Whether `method`, called on a resource, configures it and returns the same resource's builder.
pub(crate) fn configures(method: &str) -> bool {
    ["With", "Wait", "Run", "Publish", "As", "Exclude", "Disable", "On", "Configure"]
        .iter()
        .any(|prefix| {
            method
                .strip_prefix(prefix)
                .and_then(|rest| rest.chars().next())
                .is_some_and(char::is_uppercase)
        })
}
