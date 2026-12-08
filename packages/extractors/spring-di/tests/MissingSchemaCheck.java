package projections.spring;

import java.sql.SQLException;

/**
 * Prints, through {@link MissingSchema}, the failure for application contexts that failed as Spring reports them: H2
 * reporting a missing table in an empty in-memory database, with its URL and as Spring Boot's own embedded database,
 * and Derby's missing table; then the same where the advice doesn't apply: the application's own DataSource, a
 * database that isn't in memory, no Hibernate, schema generation already on and an unknown database; then HSQLDB's
 * error for a missing object or privilege, and a failure that misses no table. src/tests.rs runs it.
 */
public final class MissingSchemaCheck {
    public static void main(String[] args) {
        Exception empty = new IllegalStateException("Error creating bean with name 'singleUserInitializer'",
            new RuntimeException("could not prepare statement",
                new SQLException("Table \"USERS\" not found (this database is empty);\nSQL statement:\nselect count(*) from users", "42S04", 42104)));
        Exception derby = new RuntimeException("Error creating bean with name 'singleUserInitializer'",
            new SQLException("Table/View 'USERS' does not exist.", "42X05", 20000));
        Exception hsqldb = new RuntimeException("Error creating bean with name 'singleUserInitializer'",
            new SQLException("user lacks privilege or object not found: USERS", "42501", -5501));
        Exception unrelated = new RuntimeException("Error creating bean with name 'ordersService'",
            new IllegalArgumentException("No qualifying bean of type 'PaymentGateway'"));
        MissingSchema.Database h2 = new MissingSchema.Database(true, "jdbc:h2:mem:trading;MODE=PostgreSQL", true, true);
        Object[][] cases = {
            {empty, h2},
            {empty, new MissingSchema.Database(true, null, true, true)},
            {derby, new MissingSchema.Database(true, "jdbc:derby:memory:trading;create=true", true, true)},
            {empty, new MissingSchema.Database(false, "jdbc:h2:mem:trading", true, true)},
            {empty, new MissingSchema.Database(true, "jdbc:h2:file:./trading", true, true)},
            {empty, new MissingSchema.Database(true, "jdbc:h2:mem:trading", false, true)},
            {empty, new MissingSchema.Database(true, "jdbc:h2:mem:trading", true, false)},
            {empty, null},
            {hsqldb, new MissingSchema.Database(true, "jdbc:hsqldb:mem:trading", true, true)},
            {unrelated, h2},
        };
        for (Object[] each : cases) {
            System.out.println(MissingSchema.limitation("com.example.App", (Exception) each[0], (MissingSchema.Database) each[1]));
        }
    }
}
