//! What spring-di shares with its helper, the `javac` options its compilations use, and the values its extraction
//! starts from.

/// The stderr line that precedes the helper's diagnosis of its failure, the
/// last thing it writes, on one line (`Constants.FAILURE_MARKER` in `helper/`).
pub(crate) const FAILURE_MARKER: &str = "Projections.Spring failure:";

/// The summary of a failure the helper diagnosed: its diagnosis, with what to do, is the failure's first error, which
/// the run's log shows and shared diagnostics leave out, since it quotes the application's exceptions.
pub(crate) const HELPER_FAILED: &str =
    "spring-di couldn't start the application's context; its diagnosis, with what to do, is in the run's log";

/// `javac` options that keep a compilation that succeeds from writing warnings
/// (`-nowarn`) or notes (`-XDsuppressNotes`, such as "Recompile with
/// -Xlint:deprecation for details"), with their count. They say nothing about
/// the extraction, and a failure's diagnostics would end with them.
pub(crate) const QUIET_JAVAC: [&str; 2] = ["-nowarn", "-XDsuppressNotes"];

/// Where the Gradle init script (`GRADLE_INIT`) lists [`QUIET_JAVAC`] for every
/// Java compilation of the project's build.
pub(crate) const QUIET_JAVAC_PLACEHOLDER: &str = "PROJECTIONS_QUIET_JAVAC";

/// How long an extraction may run when its definition sets no
/// `execution.timeoutMs`: long enough for a Gradle or Maven build and a JVM
/// start, which together outlast the 30 seconds other extractors get.
pub const DEFAULT_TIMEOUT_MS: u64 = 180_000;

/// The Java release the helper is compiled for: Spring Boot 3's baseline.
pub(crate) const RELEASE: &str = "17";

/// The `ordinal` every registration has: a Spring bean factory has one registration per bean name.
pub(crate) const ORDINAL: u64 = 0;

/// The extraction's `protocolVersion`.
pub(crate) const PROTOCOL_VERSION: u64 = 0;

/// Spring properties every extraction starts the application with, so it
/// starts without the services it would otherwise start or connect to. Each is
/// a value Spring binds, not a condition, so the same beans are created;
/// `inputs.properties` overrides them.
pub const WITHOUT_SERVICES: [(&str, &str); 11] = [
    // Spring Boot's Docker Compose support would start the compose file's services.
    ("spring.docker.compose.enabled", "false"),
    // Hibernate creates, updates or drops no tables.
    ("spring.jpa.properties.hibernate.hbm2ddl.auto", "none"),
    (
        "spring.jpa.properties.jakarta.persistence.schema-generation.database.action",
        "none",
    ),
    // Kafka creates no topics, and no message listener, stream or scheduler starts.
    ("spring.kafka.admin.auto-create", "false"),
    ("spring.kafka.listener.auto-startup", "false"),
    ("spring.kafka.streams.auto-startup", "false"),
    ("spring.rabbitmq.listener.simple.auto-startup", "false"),
    ("spring.rabbitmq.listener.direct.auto-startup", "false"),
    ("spring.rabbitmq.listener.stream.auto-startup", "false"),
    ("spring.jms.listener.auto-startup", "false"),
    ("spring.quartz.auto-startup", "false"),
];
