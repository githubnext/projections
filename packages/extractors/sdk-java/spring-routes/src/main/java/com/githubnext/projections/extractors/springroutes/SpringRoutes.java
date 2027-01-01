package com.githubnext.projections.extractors.springroutes;

import com.githubnext.projections.extractor.Extractor;
import com.githubnext.projections.extractor.ExtractorFailedException;
import com.githubnext.projections.extractor.Pipeline;
import com.githubnext.projections.extractor.Request;
import com.githubnext.projections.extractor.Stage;
import com.githubnext.projections.extractor.StageFailedException;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.schema.Extraction;
import com.githubnext.projections.extractors.spring.Application;
import com.githubnext.projections.extractors.spring.BuildTool;
import com.githubnext.projections.extractors.spring.Include;
import com.githubnext.projections.extractors.spring.SpringLaunch;
import java.io.IOException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.function.Function;

/**
 * The {@code spring-routes} built-in: the HTTP routes of a Spring Boot application, read from Spring MVC's own mappings
 * after the application has started, as {@code api/v0}.
 *
 * <p>The built-in is {@link #defaults}, a composition of named stages over a {@link RouteTable}. A team's convention is
 * a stage of its own beside them. Here, only an administrator can call a handler that takes the company's
 * {@code Admin}:
 *
 * <pre>{@code
 * Stage<RouteTable> admins = new Stage<>("admins", table -> {
 *     for (Entity route : table.extraction().entities()) {
 *         if (route.data().array("parameters").contains(JsonString.of("com.example.auth.Admin"))) {
 *             route.data().put("attributes", new JsonArray(List.of(
 *                     new JsonObject().with("name", "role").with("value", "admin"))));
 *         }
 *     }
 * });
 * SpringRoutes.run(options -> SpringRoutes.defaults(options).after(SpringRoutes.STAGE_ROUTES, admins));
 * }</pre>
 */
public final class SpringRoutes {
    /** The built-in's name. */
    public static final String EXTRACTOR = "spring-routes";

    /** The schema of every extraction. */
    public static final String SCHEMA = "api/v0";

    /** Drops the routes that aren't to be drawn ({@link #select}). */
    public static final String STAGE_SELECT = "spring-routes/select";

    /** Draws an entity for each route ({@link #routes}). */
    public static final String STAGE_ROUTES = "spring-routes/routes";

    /** Writes the metadata, with what the extraction leaves out ({@link #metadata}). */
    public static final String STAGE_METADATA = "spring-routes/metadata";

    private static final List<String> LIMITATIONS = List.of(
            "Functional routes (RouterFunction), view controllers, static resources, the paths of other servlets and WebFlux's routes aren't read.",
            "The application's web server, Lifecycle beans and runners aren't started, so the routes that they register, Actuator's endpoints on a port of their own (management.server.port) and the routes of a DispatcherServlet with a context of its own are missing.",
            "Paths leave out server.servlet.context-path and spring.mvc.servlet.path.");
    private static final String APPLICATION =
            "Only the routes of controllers in the application's packages: those of Spring Boot (/error, Actuator's endpoints), of libraries and of controllers imported from other packages are left out, unless inputs.include is all.";

    private SpringRoutes() {}

    /**
     * The stage {@link #STAGE_SELECT}.
     *
     * @param include which routes to keep ({@link SpringRoutesOptions#include})
     * @return the stage
     */
    public static Stage<RouteTable> select(Include include) {
        return new Stage<>(STAGE_SELECT,
                table -> table.routes().removeIf(route -> include == Include.APPLICATION && !route.application()));
    }

    /**
     * The stage {@link #STAGE_ROUTES}.
     *
     * @return the stage
     */
    public static Stage<RouteTable> routes() {
        return new Stage<>(STAGE_ROUTES, RouteItems::draw);
    }

    /**
     * The stage {@link #STAGE_METADATA}. What an earlier stage put in the metadata stays, its limitations after these.
     *
     * @param include which routes were kept ({@link SpringRoutesOptions#include})
     * @return the stage
     */
    public static Stage<RouteTable> metadata(Include include) {
        return new Stage<>(STAGE_METADATA, table -> {
            JsonArray limitations = JsonArray.ofStrings(LIMITATIONS);
            if (include == Include.APPLICATION) {
                limitations.add(JsonString.of(APPLICATION));
            }
            Extraction extraction = table.extraction();
            JsonObject metadata = extraction.metadata() == null ? new JsonObject() : extraction.metadata();
            if (metadata.get("limitations") instanceof JsonArray earlier) {
                earlier.forEach(limitations::add);
            }
            extraction.metadata(metadata.with("include", include.value()).with("limitations", limitations));
        });
    }

    /**
     * The {@code spring-routes} built-in: its stages, in order.
     *
     * @param options the definition's inputs
     * @return the composition
     */
    public static Pipeline<RouteTable> defaults(SpringRoutesOptions options) {
        return new Pipeline<>(List.of(select(options.include()), routes(), metadata(options.include())));
    }

    /**
     * The built-in for a definition without inputs ({@link SpringRoutesOptions#defaults()}).
     *
     * @return the composition
     */
    public static Pipeline<RouteTable> defaults() {
        return defaults(SpringRoutesOptions.defaults());
    }

    /**
     * The routes of {@code application}, which is built, started and closed. That runs the repository's code, so the
     * run must be trusted.
     *
     * @param request the request
     * @param application the application, which {@link Application#read} finds in the revision
     * @return its routes, in order of path, with those of Spring Boot and of libraries
     * @throws ExtractorFailedException the application can't be built or started
     * @throws IOException the directory that the launch works in can't be written
     */
    public static List<Route> analyze(Request request, Application application) throws IOException {
        // Listed before the build, whose output would be among the files of a revision that is a copy.
        List<String> files = request.files();
        Path root = Path.of(request.root()).toAbsolutePath().normalize();
        return Helper.read(SpringLaunch.run(request, application, Helper.SPRING_ROUTES), files,
                file -> isOf(application.project(), root.resolve(file)));
    }

    /** Whether {@code file} is in the directory of {@code project}, and not in that of another project below it. */
    private static boolean isOf(Path project, Path file) {
        Path directory = file.getParent();
        while (directory.startsWith(project) && !directory.equals(project) && BuildTool.detect(directory) == null) {
            directory = directory.getParent();
        }
        return directory.equals(project);
    }

    /**
     * The extraction that {@code pipeline} draws of {@code routes}, without starting anything.
     *
     * @param routes the application's routes. The stages work on a copy of the list
     * @param pipeline the composition
     * @return the extraction, which the entry point finishes and writes
     * @throws StageFailedException a stage failed; its exception is the cause
     */
    public static Extraction compose(List<Route> routes, Pipeline<RouteTable> pipeline) {
        RouteTable table = new RouteTable(new ArrayList<>(routes), new Extraction().schema(SCHEMA));
        pipeline.run(table);
        return table.extraction();
    }

    /**
     * The extraction that {@code compose} draws of the application that the request's definition selects. A revision
     * without the application has no routes. With {@code inputs.snapshot}, it is the saved extraction as it is, and
     * neither the application nor a stage runs.
     *
     * @param request the request
     * @param compose the composition for the options: {@code SpringRoutes::defaults}, or the defaults with stages of a
     *     team's own
     * @return the extraction, which the entry point finishes and writes
     * @throws Exception the run isn't trusted, an input is invalid, the application can't be built or started, or a
     *     stage failed
     */
    public static Extraction extract(Request request, Function<SpringRoutesOptions, Pipeline<RouteTable>> compose)
            throws Exception {
        SpringRoutesOptions.requireTrust(request);
        SpringRoutesOptions options = SpringRoutesOptions.read(request);
        Pipeline<RouteTable> pipeline = compose.apply(options);
        if (options.snapshot() != null) {
            return Snapshot.read(request, options.snapshot());
        }
        Application application = Application.read(request, options.launch());
        if (application == null) {
            return new Extraction().schema(SCHEMA);
        }
        return compose(analyze(request, application), pipeline);
    }

    /**
     * Runs {@code compose} as an extractor process ({@link Extractor#run}). The built-in is
     * {@code SpringRoutes.run(SpringRoutes::defaults)}.
     *
     * @param compose the composition for the options
     */
    public static void run(Function<SpringRoutesOptions, Pipeline<RouteTable>> compose) {
        Extractor.run(request -> extract(request, compose));
    }
}
