package liquibase.integration.spring;

import org.springframework.beans.factory.InitializingBean;

/** Stands in for Liquibase's own, which changes the database as it is initialized. */
public class SpringLiquibase implements InitializingBean {
    @Override
    public void afterPropertiesSet() {
        System.out.println("DATABASE changed");
    }
}
