package com.githubnext.projections.extractors.springroutes.extend;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;

import com.githubnext.projections.extractor.Pipeline;
import com.githubnext.projections.extractor.Stage;
import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.schema.Entity;
import com.githubnext.projections.extractor.testing.Composition;
import com.githubnext.projections.extractor.testing.Preservation;
import com.githubnext.projections.extractors.spring.Include;
import com.githubnext.projections.extractors.spring.LaunchOptions;
import com.githubnext.projections.extractors.springroutes.Route;
import com.githubnext.projections.extractors.springroutes.RouteTable;
import com.githubnext.projections.extractors.springroutes.SpringRoutes;
import com.githubnext.projections.extractors.springroutes.SpringRoutesOptions;
import java.util.List;

/**
 * The extension conformance test: the conventions that the README's "Extending" section shows, composed on top of the
 * built-in through its public library alone.
 */
public final class ExtendTest {
    /** Only an administrator can call a handler that takes the company's {@code Admin}, so its route says so. */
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

    /** The routes of the company's platform library are kept as the application's own are. */
    static Stage<RouteTable> ownRoutes(Include include) {
        return new Stage<>("own-routes", table -> table.routes().removeIf(route -> include == Include.APPLICATION
                && !route.application() && !route.handlerClass().startsWith("com.example.platform.")));
    }

    static Pipeline<RouteTable> conventions(SpringRoutesOptions options) {
        return SpringRoutes.defaults(options)
                .replace(SpringRoutes.STAGE_SELECT, ownRoutes(options.include()))
                .after(SpringRoutes.STAGE_ROUTES, admins());
    }

    private static Route route(String method, String path, String controller, List<String> parameterTypes,
            boolean application) {
        List<String> none = List.of();
        return new Route(method, path, none, none, none, none, null, null, controller, "handle", parameterTypes, controller,
                null, null, application);
    }

    private static Composition composed(Include include) {
        List<Route> routes = List.of(
                route("ANY", "/error", "org.springframework.boot.Errors", List.of(), false),
                route("GET", "/orders", "com.example.shop.Orders", List.of(), true),
                route("DELETE", "/orders/{id}", "com.example.shop.Orders", List.of("com.example.auth.Admin", "long"), true),
                route("GET", "/status", "com.example.platform.Status", List.of(), false));
        SpringRoutesOptions options = new SpringRoutesOptions(null, include, LaunchOptions.defaults());
        return Preservation.compose(
                () -> SpringRoutes.compose(routes, SpringRoutes.defaults(options)),
                () -> SpringRoutes.compose(routes, conventions(options)),
                (builtIn, extended) -> {
                    extended.object("data").remove("attributes");
                    return builtIn.equals(extended);
                });
    }

    @Test
    void aTeamsConventionsComposeOnTheBuiltIn() {
        assertEqual(List.of(), composed(Include.ALL).added());
        Composition composition = composed(Include.APPLICATION);
        assertEqual(List.of("route:/status GET"), composition.added());
        assertEqual(List.of("DELETE /orders/{id} admin", "GET /orders", "GET /status"),
                composition.extraction().entities().stream().map(route -> {
                    JsonArray attributes = route.data().array("attributes");
                    return route.label() + (attributes == null ? "" : " " + ((JsonObject) attributes.get(0)).string("value"));
                }).sorted().toList());
    }
}
