package projections.spring;

import java.sql.SQLException;
import java.util.Arrays;
import java.util.List;

/**
 * Prints, through {@link MissingSchema} and {@link DataSourceUrls}, the failure for application contexts that failed as
 * Spring reports them. src/tests.rs runs it and names each case.
 */
public final class MissingSchemaCheck {
    /** A HikariCP-like pool, whose URL is its own setting ({@code spring.datasource.hikari.jdbc-url}). */
    public static final class Pool {
        private final String url;
        Pool(String url) { this.url = url; }
        public String getJdbcUrl() { return url; }
    }

    /** A data source named by {@code getUrl}, as the Tomcat and Commons DBCP pools are. */
    public static final class Simple {
        public String getUrl() { return "jdbc:derby:memory:trading"; }
    }

    /** A data source whose URL getter throws. */
    public static final class Broken {
        public String getJdbcUrl() { throw new IllegalStateException("not configured"); }
    }

    static MissingSchema.Database inMemory(String... urls) {
        return new MissingSchema.Database(Arrays.asList(urls), true, true, true);
    }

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
        String h2 = "jdbc:h2:mem:trading;MODE=PostgreSQL";
        Object[][] cases = {
            // The advice: H2, Spring Boot's embedded database (its generated URL) and Derby.
            {empty, inMemory(h2)},
            {empty, inMemory("jdbc:h2:mem:4d1c8a52-6f0e-4a3e-9d6e-1b2c3d4e5f60")},
            {derby, inMemory("jdbc:derby:memory:trading;create=true")},
            // Spring's own failure: the application's own DataSource, a file-backed database the pool connects to
            // whatever spring.datasource.url says, a data source whose URL is unknown, two of which one isn't in memory,
            // none at all, JPA that isn't Spring Boot's (excluded, or the application's own entity manager factory),
            // schema generation already on, a database that couldn't be read, HSQLDB, and a failure that misses no table.
            {empty, new MissingSchema.Database(List.of(h2), false, true, true)},
            {empty, inMemory("jdbc:h2:file:./trading")},
            {empty, inMemory((String) null)},
            {empty, inMemory(h2, "jdbc:postgresql://localhost:5432/trading")},
            {empty, inMemory()},
            {empty, new MissingSchema.Database(List.of(h2), true, false, true)},
            {empty, new MissingSchema.Database(List.of(h2), true, true, false)},
            {empty, null},
            {hsqldb, inMemory("jdbc:hsqldb:mem:trading")},
            {unrelated, inMemory(h2)},
        };
        for (Object[] each : cases) {
            System.out.println(MissingSchema.limitation("com.example.App", (Exception) each[0], (MissingSchema.Database) each[1]));
        }
        // Reading the database is best-effort: a class the application lacks, or any other failure, is no database.
        System.out.println(MissingSchema.bestEffort(() -> { throw new NoClassDefFoundError("org/springframework/orm/jpa/JpaVendorAdapter"); }));
        System.out.println(MissingSchema.bestEffort(() -> { throw new IllegalArgumentException("Could not resolve placeholder 'DATABASE_URL'"); }));
        // The URL a data source was built with, by its own getter.
        System.out.println(DataSourceUrls.of(new Pool("jdbc:h2:file:./trading")));
        System.out.println(DataSourceUrls.of(new Simple()));
        System.out.println(DataSourceUrls.of(new Broken()));
        System.out.println(DataSourceUrls.of(new Object()));
    }
}
