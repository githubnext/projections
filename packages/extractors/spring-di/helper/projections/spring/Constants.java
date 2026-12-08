package projections.spring;

import java.util.List;
import java.util.Set;
import java.util.regex.Pattern;

/** What the helper shares with the extractor that runs it, and the facts its diagnoses rely on. */
final class Constants {
    private Constants() {}

    /**
     * The stderr line that precedes the helper's diagnosis of its failure, the last thing it writes. The extractor
     * ({@code FAILURE_MARKER} in {@code src/constants.rs}) reports the line after it as its own error, so neither the
     * application's logging and stack traces before it nor the build's warnings can stand in for it.
     */
    static final String FAILURE_MARKER = "Projections.Spring failure:";

    /** A line break and the spaces around it, which the diagnosis replaces with one space to stay on one line. */
    static final Pattern LINE_BREAK = Pattern.compile("\\s*\\R\\s*");

    /**
     * The property that turns Hibernate's schema generation on or off, which Hibernate prefers to its legacy
     * {@code hibernate.hbm2ddl.auto}. spring-di sets both to {@code none} ({@code WITHOUT_SERVICES} in
     * {@code src/lib.rs}), and {@code inputs.properties} overrides them.
     */
    static final String SCHEMA_GENERATION_ACTION = "spring.jpa.properties.jakarta.persistence.schema-generation.database.action";

    /** The value of {@link #SCHEMA_GENERATION_ACTION} that has Hibernate create the tables of the application's entities. */
    static final String SCHEMA_GENERATION_CREATE = "create";

    /**
     * The entity manager factory Spring Boot's JPA auto-configuration defines (with Hibernate, the only provider it
     * configures), which is what reads {@link #SCHEMA_GENERATION_ACTION}. Named, as it is in spring-orm, an optional
     * dependency of the application.
     */
    static final String ENTITY_MANAGER_FACTORY_BEAN = "org.springframework.orm.jpa.LocalContainerEntityManagerFactoryBean";

    /**
     * The getters connection pools and data sources name their JDBC URL by: HikariCP's {@code getJdbcUrl}, the Tomcat
     * and Commons DBCP pools' and Spring's own data sources' {@code getUrl}, and H2's and Derby's {@code getURL}.
     */
    static final List<String> DATA_SOURCE_URL_GETTERS = List.of("getJdbcUrl", "getUrl", "getURL");

    /** The package of Spring Boot's own classes, such as the auto-configuration that defines its {@code DataSource}. */
    static final String SPRING_BOOT_PACKAGE = "org.springframework.boot.";

    /** JDBC URLs of databases created in memory when the application starts: H2 and Derby. */
    static final List<String> IN_MEMORY_URLS = List.of("jdbc:h2:mem:", "jdbc:derby:memory:");

    /**
     * SQLSTATEs an in-memory database reports for a table that doesn't exist, and for nothing else: the standard 42S02
     * (H2), H2's 42S04 for a database that has no tables yet, and Derby's 42X05.
     */
    static final Set<String> MISSING_TABLE_STATES = Set.of("42S02", "42S04", "42X05");
}
