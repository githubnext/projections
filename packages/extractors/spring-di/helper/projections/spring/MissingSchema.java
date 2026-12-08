package projections.spring;

import java.sql.SQLException;
import java.util.Collections;
import java.util.IdentityHashMap;
import java.util.Set;

/**
 * Whether an application context failed to start because it read a table that its embedded database doesn't have.
 * spring-di runs no migrations or SQL scripts and turns Hibernate's schema generation off, so an in-memory database
 * starts empty. When Hibernate is on the classpath and its schema generation is still off, the failure names the
 * {@code inputs.properties} that let Hibernate create the tables of the application's entities.
 */
final class MissingSchema {
    private MissingSchema() {}

    /**
     * The database the application context started with: its {@code spring.datasource.url} ({@code null} when it
     * sets none, so Spring Boot creates an embedded one), whether Hibernate is on the classpath and whether
     * Hibernate's schema generation is still off, as spring-di's defaults leave it.
     */
    record Database(String url, boolean hibernate, boolean generationOff) {
        /** Whether the database is created in memory when the application starts, and so starts empty. */
        boolean inMemory() {
            return url == null || Constants.IN_MEMORY_URLS.stream().anyMatch(url::startsWith);
        }
    }

    /** The failure for {@code application}'s context failing with {@code error}, or null when no table is missing. */
    static String limitation(String application, Throwable error, Database database) {
        if (!database.inMemory() || !database.hibernate() || !database.generationOff()) return null;
        SQLException missing = null;
        Set<Throwable> seen = Collections.newSetFromMap(new IdentityHashMap<>());
        for (Throwable cause = error; cause != null && seen.add(cause); cause = cause.getCause()) {
            if (cause instanceof SQLException sql && missingTable(sql)) missing = sql;
        }
        if (missing == null) return null;
        String detail = Constants.LINE_BREAK.matcher(String.valueOf(missing.getMessage()).strip()).replaceAll(" ");
        return application + "'s application context reads a table its embedded database doesn't have (" + detail
            + "). spring-di starts the application without migrations, SQL scripts or Hibernate's schema generation, so "
            + "an in-memory database starts empty. To let Hibernate create the tables of the application's entities, set "
            + "inputs.properties " + String.join(" and ", Constants.SCHEMA_GENERATION) + " to "
            + Constants.SCHEMA_GENERATION_CREATE + ".";
    }

    /** Whether {@code error} is an embedded database's report that a table doesn't exist. */
    private static boolean missingTable(SQLException error) {
        String state = error.getSQLState();
        if (state == null) return false;
        if (Constants.MISSING_TABLE_STATES.contains(state)) return true;
        return state.equals(Constants.HSQLDB_OBJECT_NOT_FOUND_STATE)
            && error.getErrorCode() == Constants.HSQLDB_OBJECT_NOT_FOUND_CODE;
    }
}
