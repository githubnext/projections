//! The names, kinds and prefixes the built-in writes, which an extension's own items stay apart from.

/// The built-in's name: what the helper reads, whatever the ID of the definition that runs the composition.
pub const EXTRACTOR: &str = "dotnet-di";

/// The schema of its extraction.
pub const SCHEMA: &str = "architecture/v0";

/// The vocabulary every extraction declares, defined in `docs/models/dependency-injection-model.md`.
pub const VOCABULARY: &str = "dependency-injection/v0";

/// Draws each registration, the service it registers and the link between them, in the collection's order.
pub const STAGE_REGISTRATIONS: &str = "dotnet-di/registrations";
/// Draws the implementation type each type or instance registration binds its service to.
pub const STAGE_IMPLEMENTATIONS: &str = "dotnet-di/implementations";
/// Draws what each constructed implementation depends on, by the container's own constructor selection.
pub const STAGE_DEPENDENCIES: &str = "dotnet-di/dependencies";
/// Says what the extraction always leaves out.
pub const STAGE_LIMITATIONS: &str = "dotnet-di/limitations";

/// The ID prefix of a service: `service:<type>:<key>`.
pub const SERVICE_PREFIX: &str = "service:";
/// The ID prefix of an implementation type: `implementation:<type>`.
pub const IMPLEMENTATION_PREFIX: &str = "implementation:";
/// The ID prefix of a relationship: `edge:<kind>:<ends as a JSON array>`.
pub const EDGE_PREFIX: &str = "edge:";
/// What separates a registration's service from its binding in its ID: `<service>:registration:<binding>`.
pub const REGISTRATION_INFIX: &str = ":registration:";
/// What a factory binding's ID starts with, before its source's identity.
pub const FACTORY_BINDING: &str = "factory:";

/// The entity kind of a service, of a registration and of an implementation type.
pub const SERVICE: &str = "service";
pub const REGISTRATION: &str = "registration";
pub const IMPLEMENTATION: &str = "implementation";

/// The relationship kinds: a service's registration, a registration's implementation, an implementation's dependency.
pub const REGISTRATION_RELATIONSHIP: &str = "registration";
pub const IMPLEMENTS: &str = "implements";
pub const DEPENDS_ON: &str = "dependsOn";

/// How a registration binds its service: to an implementation type, to an instance or to a factory.
pub const TYPE_REGISTRATION: &str = "type";
pub const INSTANCE_REGISTRATION: &str = "instance";
pub const FACTORY_REGISTRATION: &str = "factory";

/// What encloses a closed generic type's arguments in its ID, and separates them.
pub const GENERIC_OPEN: char = '[';
pub const GENERIC_CLOSE: char = ']';
pub const ARGUMENT_SEPARATOR: char = ',';

/// The key of a service registered without one, in its ID and as it reads.
pub const UNKEYED: &str = "unkeyed";

/// The confidence of what the application's container holds, and of what is derived from it by the container's rules.
pub const AUTHORITATIVE: &str = "authoritative";
pub const DERIVED: &str = "derived";

/// The occurrence a binding registered again for one service is told apart by: `#2`, `#3`, ….
pub const OCCURRENCE: &str = "#";
/// The first occurrence that writes its number: the second.
pub const FIRST_NUMBERED_OCCURRENCE: usize = 2;

/// The metadata keys of the registrations whose key has no stable identity, and of the implementations no public
/// constructor of which the container could call.
pub const UNIDENTIFIED_KEYED_REGISTRATIONS: &str = "unidentifiedKeyedRegistrations";
pub const UNCONSTRUCTABLE_IMPLEMENTATIONS: &str = "unconstructableImplementations";
pub const LIMITATIONS_KEY: &str = "limitations";

/// What the extraction always leaves out, listed in `metadata.limitations`.
pub const LIMITATIONS: [&str; 2] = [
    "Factory registrations are recorded, not invoked. Instance state is not serialized. Registration ordinal is scoped to service type and key.",
    "Constructor dependencies are derived by applying the container's own constructor selection to type registrations; factory, instance and open generic registrations contribute no dependency edges.",
];

/// The input of placeholder configuration values.
pub const APP_CONFIGURATION: &str = "appConfiguration";

/// Host settings a configuration key of the same name would change (case-insensitively), which a placeholder for
/// the application's configuration must not: the host reads its own configuration from where the placeholders go.
pub const HOST_SETTINGS: [&str; 15] = [
    "applicationName",
    "captureStartupErrors",
    "contentRoot",
    "detailedErrors",
    "environment",
    "hostingStartupAssemblies",
    "hostingStartupExcludeAssemblies",
    "http_ports",
    "https_ports",
    "preventHostingStartup",
    "shutdownTimeoutSeconds",
    "startupAssembly",
    "suppressStatusMessages",
    "urls",
    "webroot",
];

/// The characters System.Text.Json's default encoder writes escaped, beside control characters and every
/// non-ASCII one, in the JSON array of a relationship's ends in its ID.
pub const ESCAPED: [char; 7] = ['"', '&', '\'', '+', '<', '>', '`'];
/// The last control character, and DEL, which System.Text.Json's default encoder writes escaped too.
pub const LAST_CONTROL: char = '\u{1f}';
pub const DELETE: char = '\u{7f}';
/// The most UTF-16 code units one character takes.
pub const UTF16_UNITS: usize = 2;
