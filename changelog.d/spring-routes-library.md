---
section: authoring
---

- **A Java library reads a Spring Boot application's HTTP routes** (#1785). `com.githubnext.projections:projections-spring-routes`, released with the Java extractor SDK, starts the application through the shared launch, reads the routes that Spring MVC registered for its controllers and draws them as `api/v0`, in three named stages (`spring-routes/select`, `spring-routes/routes`, `spring-routes/metadata`) that a team can compose its own routing conventions on ([its README](packages/extractors/sdk-java/spring-routes/README.md)). It is the library of the `spring-routes` built-in, which the CLI doesn't have yet.
