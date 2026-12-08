package projections.spring;

import java.sql.SQLException;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Set;

/**
 * Whether an application context failed to start because it read a table that its in-memory database doesn't have.
 * spring-di runs no migrations or SQL scripts and turns Hibernate's schema generation off, so an in-memory database
 * starts empty. When that database is Spring Boot's own and Hibernate's schema generation, still off, would create
 * the application's tables in it, the failure names the {@code inputs.properties} that turns schema generation on.
 */
final class MissingSchema {
    private MissingSchema() {}

    /**
     * The database the application context started with. {@code bootDataSource}: every {@code DataSource} bean is
     * Spring Boot's own, so it is the database {@code url} names, or Spring Boot's embedded database when {@code url}
     * is {@code null}, and the one Hibernate generates the schema in. {@code hibernate}: Hibernate is on the classpath.
     * {@code generationOff}: Hibernate's schema generation keeps spring-di's default, off.
     */
    record Database(boolean bootDataSource, String url, boolean hibernate, boolean generationOff) {
        /** Whether the database is created in memory when the application starts, and so starts empty. */
        boolean inMemory() {
            return bootDataSource && (url == null || Constants.IN_MEMORY_URLS.stream().anyMatch(url::startsWith));
        }
    }

    /**
     * The failure for {@code application}'s context failing with {@code error}, or null when no table is missing, or
     * {@code database} is unknown ({@code null}) or not one Hibernate could create the tables in. It leads with what
     * to set: the missing table's details follow in Spring's own failure, which can be long.
     */
    static String limitation(String application, Throwable error, Database database) {
        if (database == null || !database.inMemory() || !database.hibernate() || !database.generationOff()) return null;
        boolean missing = false;
        Set<Throwable> seen = Collections.newSetFromMap(new IdentityHashMap<>());
        for (Throwable cause = error; cause != null && seen.add(cause); cause = cause.getCause()) {
            missing |= cause instanceof SQLException sql && sql.getSQLState() != null
                && Constants.MISSING_TABLE_STATES.contains(sql.getSQLState());
        }
        if (!missing) return null;
        return application + "'s application context reads a table its in-memory database doesn't have: spring-di "
            + "starts the application without migrations, SQL scripts or Hibernate's schema generation, so the database "
            + "starts empty. To let Hibernate create the tables of the application's entities, set inputs.properties "
            + Constants.SCHEMA_GENERATION_ACTION + " to " + Constants.SCHEMA_GENERATION_CREATE + ".";
    }
}
