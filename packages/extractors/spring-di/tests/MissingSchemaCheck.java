package projections.spring;

import java.sql.SQLException;

/**
 * Prints, through {@link MissingSchema}, the failure for application contexts that failed as Spring reports them: H2
 * reporting a missing table in an empty in-memory database, the same with no datasource URL (Spring Boot's own
 * embedded database), the same in a database that isn't in memory, without Hibernate, with Hibernate's schema
 * generation already on, HSQLDB's missing object, and a failure that misses no table. src/tests.rs runs it.
 */
public final class MissingSchemaCheck {
    public static void main(String[] args) {
        Exception empty = new IllegalStateException("Error creating bean with name 'singleUserInitializer'",
            new RuntimeException("could not prepare statement",
                new SQLException("Table \"USERS\" not found (this database is empty);\nSQL statement:\nselect count(*) from users", "42S04", 42104)));
        Exception hsqldb = new RuntimeException("Error creating bean with name 'singleUserInitializer'",
            new SQLException("user lacks privilege or object not found: USERS", "42501", -5501));
        Exception privilege = new RuntimeException("Error creating bean with name 'singleUserInitializer'",
            new SQLException("user lacks privilege or object not found: USERS", "42501", -5502));
        Exception unrelated = new RuntimeException("Error creating bean with name 'ordersService'",
            new IllegalArgumentException("No qualifying bean of type 'PaymentGateway'"));
        MissingSchema.Database h2 = new MissingSchema.Database("jdbc:h2:mem:trading;MODE=PostgreSQL", true, true);
        Object[][] cases = {
            {empty, h2},
            {empty, new MissingSchema.Database(null, true, true)},
            {empty, new MissingSchema.Database("jdbc:postgresql://localhost:5432/trading", true, true)},
            {empty, new MissingSchema.Database("jdbc:h2:mem:trading", false, true)},
            {empty, new MissingSchema.Database("jdbc:h2:mem:trading", true, false)},
            {hsqldb, new MissingSchema.Database("jdbc:hsqldb:mem:trading", true, true)},
            {privilege, new MissingSchema.Database("jdbc:hsqldb:mem:trading", true, true)},
            {unrelated, h2},
        };
        for (Object[] each : cases) {
            System.out.println(MissingSchema.limitation("com.example.App", (Exception) each[0], (MissingSchema.Database) each[1]));
        }
    }
}
