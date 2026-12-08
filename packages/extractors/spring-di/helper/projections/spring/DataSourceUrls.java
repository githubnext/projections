package projections.spring;

import java.lang.reflect.Method;

/**
 * The JDBC URL a {@code DataSource} the application context built connects to, read from the data source itself once
 * its properties are bound: {@code spring.datasource.url}, Spring Boot's embedded database's URL when that is unset,
 * or a pool's own setting such as {@code spring.datasource.hikari.jdbc-url}, whichever it uses.
 */
final class DataSourceUrls {
    private DataSourceUrls() {}

    /** {@code dataSource}'s JDBC URL, by the first getter of {@link Constants#DATA_SOURCE_URL_GETTERS} it has; null when unknown. */
    static String of(Object dataSource) {
        for (String getter : Constants.DATA_SOURCE_URL_GETTERS) {
            try {
                Method method = dataSource.getClass().getMethod(getter);
                if (method.getReturnType() != String.class) continue;
                return (String) method.invoke(dataSource);
            } catch (NoSuchMethodException absent) {
                // The next getter.
            } catch (ReflectiveOperationException | RuntimeException | LinkageError unreadable) {
                return null;
            }
        }
        return null;
    }
}
