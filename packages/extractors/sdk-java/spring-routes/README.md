---
description: "spring-routes' library in Java: a started Spring Boot application's HTTP routes, the options and the named stages a team composes its conventions on"
---

# Spring routes

`com.githubnext.projections:projections-spring-routes` is the library of the
`spring-routes` built-in, on the [Java extractor SDK](../README.md): the HTTP
routes of a Spring Boot application, read from Spring MVC's own mappings once
the application has started, and drawn as `api/v0` with named stages that a team
composes its own conventions on rather than fork it. Its package is
`com.githubnext.projections.extractors.springroutes`. It depends on the SDK, on
[`projections-spring`](../spring/README.md), whose
[shared launch](../spring/README.md#the-shared-launch) starts the application,
and on the JDK, from Java 17. It's released with the SDK
([installing](../README.md#installing)), at the CLI's version:

```xml
<dependency>
  <groupId>com.githubnext.projections</groupId>
  <artifactId>projections-spring-routes</artifactId>
  <version>VERSION</version>
</dependency>
```

The CLI doesn't have the built-in yet
([#1785](https://github.com/githubnext/projections/issues/1785)). It will be
this library's default composition, `SpringRoutes.run(SpringRoutes::defaults)`.

## How it reads the application

The shared launch builds the application with its own Gradle or Maven build and
runs its main method with the
[helper](src/main/resources/com/githubnext/projections/extractors/springroutes/helper/projections/spring/routes),
first-party Java source this library ships as resources. The application keeps
its own web type, but Spring starts no web server, management server or message
listener. Once its context has started, and before any runner is called, the
helper reads the context's handler mappings, writes their routes as JSON and
closes the application.

Starting the application runs the repository's code, so the run must be trusted.
An application without a Spring MVC handler mapping, such as a reactive one,
fails, saying so. One that needs a service that isn't running, such as its
database, fails with the inputs to set. The launch also keeps Hibernate from
creating tables, so an application that reads one from its in-memory database
while it starts fails too, until `inputs.properties` sets
`spring.jpa.properties.jakarta.persistence.schema-generation.database.action` to
`create`.

## What it draws

A `route` entity for each HTTP method and path of each mapping. Its ID is
`route:<path> <method>` and then, each after a space and in this order, whatever
else the mapping asks of a request, in Spring's own text, written as JSON:

| In the ID         | What the mapping has                                   |
| ----------------- | ------------------------------------------------------ |
| `consumes <list>` | `consumes`, or a `Content-Type` among its `headers`    |
| `produces <list>` | `produces`, or an `Accept` among its `headers`         |
| `params <list>`   | `params`                                               |
| `headers <list>`  | Its other `headers`                                    |
| `version <text>`  | `version`, as `"1.1"` or `"1.2+"` (Spring Framework 7) |
| `custom <text>`   | Conditions of the application's own: their classes     |
| `handler <text>`  | The handler, only where the rest may not tell it apart |

`GET /orders/{id}` is `route:/orders/{id} GET`, and a handler beside it that
asks for the parameter `expand` is `route:/orders/{id} GET params ["expand"]`.
The conditions are in the ID whether or not another route has the same method
and path, so adding a handler doesn't change the ID of one that was there. A
list is sorted, and a mapping that names no method is `ANY`. Two custom
conditions of the same class read the same, so a route under one always has its
handler in its ID. Two routes that are otherwise the same have theirs too, as
when one handler takes `GET` and `POST` and another only `GET`; Spring itself
fails a request for both as ambiguous. Overloads have the same name, so they
have the types of their parameters as well. When code registers one handler
twice, the second route's ID ends in `#2`. Only in these last three cases does
adding a route change the ID of one that was there, and it never gives that ID
to another handler.

The data is `signature` (`OrdersController.read params expand`), `verbs`,
`path`, `consumes`, `produces`, `params`, `headers`, `version`,
`customCondition` (the condition's class, then its own text if it has any; of
several, the classes and then the texts, joined with `&`), `controller` and
`handler` (the class and the method), `parameters` (their types, erased) and
`inheritedFrom` (the class or interface that declares the method, when it isn't
the controller). All are always there, empty or null when the mapping has none.
A custom condition's own text is in the data alone, because it may differ from
run to run, as a set's may. The route then shows as changed.

The evidence is the source file and the first line of the handler that has code,
as the class file gives them. A file is named only when exactly one of the
revision's can be the one that declares the class, by its name and its package's
directories. Below a `kotlin` directory, the first of those may be missing. A
class that `inputs.project` itself compiles is looked for in that project alone,
because another project, beside it or below it, may have a class of the same
name. One that it compiles from a directory outside its own has no place. Only
the files of the definition's own project are looked at, so an `inputs.project`
outside it, such as `../app`, gives its own controllers none either.

`metadata.limitations` says what isn't read: what no controller's method handles
(functional routes, view controllers, static resources and other servlets),
WebFlux's routes, the routes of what isn't started, and the context path and
servlet path, which aren't part of a mapping.

## The core

- `SpringRoutesOptions.read(request)` reads the definition's inputs once, and
  it's the only class that reads them: `snapshot`, `include` and the launch's,
  `launch()` (`LaunchOptions`: `project`, `build`, `mainClass`, `properties`,
  `profiles`). `include` is `application`, which keeps only the routes of
  controllers in the application's packages, or `all`, which also keeps Spring
  Boot's `/error`, Actuator's endpoints, the controllers of libraries and those
  that the application imports from other packages.
- `Route` is a route as Spring registered it: what it asks of a request, its
  controller, handler and parameter types, the class that declares the handler
  and that class's file and line, and whether it's the application's own.
- `Application.read(request, options.launch())` finds the application in the
  revision, and `SpringRoutes.analyze(request, application)` builds it, starts
  it and returns its routes.
- `SpringRoutes.compose(routes, pipeline)` draws a list of routes with a
  composition, without starting anything: a test's own, say.
- `SpringRoutes.extract(request, compose)` is the whole extractor: it checks the
  run's trust, reads the options, starts the application and draws its routes
  with `compose(options)`. A saved extraction (`inputs.snapshot`) is drawn as it
  is, without the stages, and needs no trust: the
  [document](../../../../docs/contracts/saved-documents.md#saved-extractions)
  that `projections show --output` writes, or the
  [result](../../../../docs/contracts/extractor-result.md) that an extractor
  publishes. A revision without the file, or without the project, has no routes.
  `SpringRoutes.run(compose)` runs `extract` as the extractor process.

## Stages

Stages run in order over a shared `RouteTable`: the `routes()` that are left to
draw, and the `extraction()` drawn so far.

| Stage                    | Constant         | What it does                                                                  |
| ------------------------ | ---------------- | ----------------------------------------------------------------------------- |
| `spring-routes/select`   | `STAGE_SELECT`   | Keeps the application's routes, or every route with `include: all`.           |
| `spring-routes/routes`   | `STAGE_ROUTES`   | Draws a `route` entity for each route.                                        |
| `spring-routes/metadata` | `STAGE_METADATA` | Writes `include` and the limitations, what the extraction leaves out and why. |

Each stage has a factory on `SpringRoutes` that makes it: `select(include)`,
`routes()` and `metadata(include)`. `SpringRoutes.defaults(options)` is the
built-in, built from them; no stage reads the inputs while it runs.
`SpringRoutes.defaults()` is the built-in for a definition without inputs.

The SDK's `Pipeline` has `before`, `after`, `replace` and `without`; naming a
stage the composition lacks, or two stages with one name, fails as it's
composed, before the application is built. Give the items a stage adds a prefix
of its own (`gateway:`), so they never collide with the built-in's `route:`.

## Extending

A team's conventions are stages of its own, composed on top of `defaults`, in a
custom extractor: a small Java program that runs `SpringRoutes.run`. This one
knows two things about the company's applications that Spring doesn't:

- **A parameter that says who may call.** Only an administrator can call a
  handler that takes the company's `Admin`. After `routes`, a stage says so
  beside the route's signature, as one of the `attributes` that the
  [`api`](../../../renderers/api/README.md) renderer shows there.
- **A platform library.** The controllers of the company's platform library are
  the application's own. A stage in place of `select` keeps their routes too.

```java
import com.githubnext.projections.extractor.Pipeline;
import com.githubnext.projections.extractor.Stage;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.schema.Entity;
import com.githubnext.projections.extractors.spring.Include;
import com.githubnext.projections.extractors.springroutes.RouteTable;
import com.githubnext.projections.extractors.springroutes.SpringRoutes;
import com.githubnext.projections.extractors.springroutes.SpringRoutesOptions;
import java.util.List;

public final class Routes {
    static Stage<RouteTable> admins() {
        return new Stage<>("admins", table -> {
            for (Entity route : table.extraction().entities()) {
                if (route.data().array("parameters").contains(JsonString.of("com.example.auth.Admin"))) {
                    route.data().put("attributes", new JsonArray(List.of(
                            new JsonObject().with("name", "role").with("value", "admin"))));
                }
            }
        });
    }

    static Stage<RouteTable> ownRoutes(Include include) {
        return new Stage<>("own-routes", table -> table.routes().removeIf(route -> include == Include.APPLICATION
                && !route.application() && !route.handlerClass().startsWith("com.example.platform.")));
    }

    static Pipeline<RouteTable> conventions(SpringRoutesOptions options) {
        return SpringRoutes.defaults(options)
                .replace(SpringRoutes.STAGE_SELECT, ownRoutes(options.include()))
                .after(SpringRoutes.STAGE_ROUTES, admins());
    }

    public static void main(String[] args) {
        SpringRoutes.run(Routes::conventions);
    }
}
```

```json
{
  "id": "routes",
  "extractor": {
    "command": ["java", "-jar", "tools/routes/target/routes.jar"],
    "sources": ["tools/routes"]
  },
  "renderer": "api",
  "inputs": {"project": "services/orders"},
  "execution": {"timeoutMs": 300000, "network": true, "environment": ["JAVA_HOME"]}
}
```

[`ExtendTest`](src/test/java/com/githubnext/projections/extractors/springroutes/extend/ExtendTest.java)
is the extension conformance test: it composes these two stages through this
library alone and holds them to the extension conformance harness,
`projections-extractor-testing`'s `Preservation.compose`. Every route the
built-in draws is there, as the built-in draws it, but for the `attributes`,
which the built-in never writes and which are the one change to its items this
library documents; and the composition is deterministic.

## Tests

```sh
java packages/extractors/sdk-java/Build.java test     # the SDK's tests, this library's among them
java packages/extractors/sdk-java/Build.java test SpringRoutesTest
java packages/extractors/sdk-java/spring-routes/tests/Check.java   # the reader's, on real applications
```

`SpringRoutesTest` checks how routes are drawn, `OptionsTest` the inputs and the
snapshot, and `HelperTest` the helper's JSON, how it's read back and which file
declares a handler. `LiveTest` runs the built-in as the extractor process, with
POSIX shell scripts in the place of the project's build, `javac` and `java`, so
it skips on Windows. None of them needs Spring. [`Check`](tests/Check.java)
does: it starts the applications in [`tests/fixtures`](tests/fixtures) on
several versions of Spring Boot, with Maven, and compares the routes the
helper's reader finds in them.
