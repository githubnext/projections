---
section: fixes
---

- **`spring-di` says how to create the schema of an embedded database** (#676). spring-di runs no migrations, SQL scripts or Hibernate schema generation, so an application that reads its tables while starting failed against an in-memory database (H2, HSQLDB or Derby) with only Spring's "table not found". When Hibernate is on the classpath, the failure now names the `inputs.properties` to set to `create` so that Hibernate creates the tables of the application's entities: `spring.jpa.properties.hibernate.hbm2ddl.auto` and `spring.jpa.properties.jakarta.persistence.schema-generation.database.action`.
