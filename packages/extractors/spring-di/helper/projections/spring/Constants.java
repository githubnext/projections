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
     * The properties that turn Hibernate's schema generation on or off. spring-di sets both to {@code none}
     * ({@code WITHOUT_SERVICES} in {@code src/lib.rs}), and {@code inputs.properties} overrides them.
     */
    static final List<String> SCHEMA_GENERATION = List.of(
        "spring.jpa.properties.hibernate.hbm2ddl.auto",
        "spring.jpa.properties.jakarta.persistence.schema-generation.database.action");

    /** The value of {@link #SCHEMA_GENERATION} that has Hibernate create the tables of the application's entities. */
    static final String SCHEMA_GENERATION_CREATE = "create";

    /** A class every Hibernate ORM version has, whose presence means the application uses Hibernate. */
    static final String HIBERNATE_CLASS = "org.hibernate.SessionFactory";

    /** The Spring property naming the application's database. */
    static final String DATASOURCE_URL = "spring.datasource.url";

    /** JDBC URLs of databases created in memory when the application starts: H2, HSQLDB and Derby. */
    static final List<String> IN_MEMORY_URLS = List.of("jdbc:h2:mem:", "jdbc:hsqldb:mem:", "jdbc:derby:memory:");

    /**
     * SQLSTATEs an embedded database reports for a table that doesn't exist: the standard 42S02 (H2 and others), H2's
     * 42S04 for a database that has no tables yet, and Derby's 42X05.
     */
    static final Set<String> MISSING_TABLE_STATES = Set.of("42S02", "42S04", "42X05");

    /** HSQLDB's SQLSTATE for an object that doesn't exist, which it shares with a missing privilege. */
    static final String HSQLDB_OBJECT_NOT_FOUND_STATE = "42501";

    /** HSQLDB's error code for an object that doesn't exist, which tells it from a missing privilege. */
    static final int HSQLDB_OBJECT_NOT_FOUND_CODE = -5501;
}
