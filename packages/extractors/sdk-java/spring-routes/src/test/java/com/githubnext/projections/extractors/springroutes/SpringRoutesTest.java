package com.githubnext.projections.extractors.springroutes;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.Stage;
import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.schema.Entity;
import com.githubnext.projections.extractor.schema.Extraction;
import com.githubnext.projections.extractors.spring.Include;
import com.githubnext.projections.extractors.spring.LaunchOptions;
import java.util.Arrays;
import java.util.List;

/** What the stages draw of routes, without an application. */
public final class SpringRoutesTest {
    private static final List<String> NONE = List.of();

    /** {@code GET /orders} with one condition at most, which the arguments before {@code handler} give. */
    private static Route orders(List<String> consumes, List<String> produces, List<String> params, List<String> headers,
            String version, String customCondition, String handler) {
        return new Route("GET", "/orders", consumes, produces, params, headers, version, customCondition,
                "com.example.Orders", handler, NONE, "com.example.Orders", null, null, true);
    }

    private static Route orders(String handler) {
        return orders(NONE, NONE, NONE, NONE, null, null, handler);
    }

    private static Extraction drawn(Include include, Route... routes) {
        return SpringRoutes.compose(List.of(routes),
                SpringRoutes.defaults(new SpringRoutesOptions(null, include, LaunchOptions.defaults())));
    }

    private static List<String> ids(Route... routes) {
        return drawn(Include.APPLICATION, routes).entities().stream().map(Entity::id).toList();
    }

    @Test
    void aRouteSaysWhatItAsksForAndWhatHandlesIt() {
        Route route = new Route("POST", "/orders/{id}", List.of("application/json", "text/*"),
                List.of("application/xml"), List.of("!debug", "mode=full"), List.of("X-Level!=1"), "1.2+",
                "com.example.Tenant [north]", "com.example.Shop$OrdersController", "place",
                List.of("long", "java.lang.String[]"), "com.example.Orders", "src/main/java/com/example/Orders.java", 12L,
                true);
        String id = """
                route:/orders/{id} POST consumes ["application/json","text/*"] produces ["application/xml"] \
                params ["!debug","mode=full"] headers ["X-Level!=1"] version "1.2+" custom "com.example.Tenant" \
                handler "com.example.Shop$OrdersController.place"\
                """;
        String conditions = " consumes application/json, text/* produces application/xml params !debug, mode=full"
                + " headers X-Level!=1 version 1.2+ custom com.example.Tenant [north]";
        assertEqual(Json.parse("""
                {"id": %s, "kind": "route", "label": "POST /orders/{id}",
                "confidence": "authoritative", "data": {"signature": "Shop.OrdersController.place%s", "verbs": ["POST"],
                "path": "/orders/{id}", "consumes": ["application/json", "text/*"], "produces": ["application/xml"],
                "params": ["!debug", "mode=full"], "headers": ["X-Level!=1"], "version": "1.2+",
                "customCondition": "com.example.Tenant [north]", "controller": "com.example.Shop$OrdersController",
                "handler": "place", "parameters": ["long", "java.lang.String[]"], "inheritedFrom": "com.example.Orders"},
                "evidence": [{"kind": "spring-routes", "source": "src/main/java/com/example/Orders.java",
                "location": {"line": 12}}]}""".formatted(Json.quote(id), conditions)),
                drawn(Include.APPLICATION, route).entities().get(0).json());
    }

    @Test
    void aRouteWithoutConditionsOrAKnownPlaceSaysSo() {
        assertEqual(Json.parse("""
                {"id": "route:/orders GET", "kind": "route", "label": "GET /orders", "confidence": "authoritative",
                "data": {"signature": "Orders.list", "verbs": ["GET"], "path": "/orders", "consumes": [], "produces": [],
                "params": [], "headers": [], "version": null, "customCondition": null,
                "controller": "com.example.Orders", "handler": "list", "parameters": [], "inheritedFrom": null}}"""),
                drawn(Include.APPLICATION, orders("list")).entities().get(0).json());
        Route unlined = new Route("GET", "/", NONE, NONE, NONE, NONE, null, null, "Home", "home", NONE, "Home", "Home.java",
                null, true);
        assertEqual(Json.parse("[{\"kind\": \"spring-routes\", \"source\": \"Home.java\"}]"),
                drawn(Include.APPLICATION, unlined).entities().get(0).json().get("evidence"));
    }

    @Test
    void eachConditionTellsRoutesApartWithoutChangingTheIdOfAnother() {
        List<String> a = List.of("a");
        Route[] routes = {orders("list"), orders(a, NONE, NONE, NONE, null, null, "list"),
            orders(NONE, a, NONE, NONE, null, null, "list"), orders(NONE, NONE, a, NONE, null, null, "list"),
            orders(NONE, NONE, NONE, a, null, null, "list"), orders(NONE, NONE, NONE, NONE, "a", null, "list"),
            orders(NONE, NONE, NONE, NONE, null, "a", "list")};
        assertEqual("""
                route:/orders GET
                route:/orders GET consumes ["a"]
                route:/orders GET produces ["a"]
                route:/orders GET params ["a"]
                route:/orders GET headers ["a"]
                route:/orders GET version "a"
                route:/orders GET custom "a" handler "com.example.Orders.list"
                """.lines().toList(), ids(routes));
        assertEqual(ids(routes), Arrays.stream(routes).flatMap(route -> ids(route).stream()).toList());
    }

    /** Without quotes the first two read the same, and so do the next two. The last has quotes of its own. */
    @Test
    void conditionsThatReadAlikeHaveIdsOfTheirOwn() {
        assertEqual("""
                route:/orders GET params ["p=x"] headers ["X"]
                route:/orders GET params ["p=x headers X"]
                route:/orders GET params ["a","b"]
                route:/orders GET params ["a, b"]
                route:/orders GET params ["a\\",\\"b"]
                """.lines().toList(),
                ids(orders(NONE, NONE, List.of("p=x"), List.of("X"), null, null, "list"),
                        orders(NONE, NONE, List.of("p=x headers X"), NONE, null, null, "list"),
                        orders(NONE, NONE, List.of("a", "b"), NONE, null, null, "list"),
                        orders(NONE, NONE, List.of("a, b"), NONE, null, null, "list"),
                        orders(NONE, NONE, List.of("a\",\"b"), NONE, null, null, "list")));
    }

    /** It may be new in every run: a set, for one, may be printed in another order. */
    @Test
    void whatACustomConditionSaysIsNotInTheId() {
        for (String text : List.of("com.example.Roles", "com.example.Roles [ADMIN, USER]", "com.example.Roles [USER, ADMIN]")) {
            assertEqual(List.of("route:/orders GET custom \"com.example.Roles\" handler \"com.example.Orders.list\""),
                    ids(orders(NONE, NONE, NONE, NONE, null, text, "list")));
        }
    }

    /** The ID has only the class of a custom condition, so it has the handler too: East comes first and moves no other. */
    @Test
    void aRouteUnderACustomConditionKeepsItsIdWhenAnotherIsAdded() {
        Route north = tenant("North");
        Route south = tenant("South");
        List<String> ids = List.of("route:/orders GET custom \"com.example.Tenant\" handler \"com.example.North.list\"",
                "route:/orders GET custom \"com.example.Tenant\" handler \"com.example.South.list\"");
        assertEqual(ids.subList(0, 1), ids(north));
        assertEqual(ids, ids(north, south));
        assertEqual(ids, ids(tenant("East"), north, south).subList(1, 3));
    }

    private static Route tenant(String controller) {
        return new Route("GET", "/orders", NONE, NONE, NONE, NONE, null, "com.example.Tenant [" + controller + "]",
                "com.example." + controller, "list", NONE, "com.example." + controller, null, null, true);
    }

    @Test
    void overloadsUnderACustomConditionKeepTheirIdsWhenAnotherIsAdded() {
        List<String> ids = List.of("route:/users GET custom \"com.example.Since\" handler \"com.example.Users.list(java.lang.Long)\"",
                "route:/users GET custom \"com.example.Since\" handler \"com.example.Users.list(java.lang.String, int)\"");
        Route after = overload("java.lang.Long");
        Route named = overload("java.lang.String", "int");
        assertEqual(ids, ids(after, named));
        assertEqual(ids, ids(overload("java.lang.Integer"), after, named).subList(1, 3));
    }

    private static Route overload(String... parameters) {
        return new Route("GET", "/users", NONE, NONE, NONE, NONE, null, "com.example.Since [" + parameters[0] + "]",
                "com.example.Users", "list", List.of(parameters), "com.example.Users", null, null, true);
    }

    @Test
    void routesThatNothingElseTellsApartSayTheirHandler() {
        List<String> ids = List.of("route:/orders GET handler \"com.example.Orders.b\"",
                "route:/orders GET handler \"com.example.Orders.c\"");
        assertEqual(ids, ids(orders("b"), orders("c")));
        assertEqual(ids, ids(orders("a"), orders("b"), orders("c")).subList(1, 3));
    }

    @Test
    void aHandlerThatIsRegisteredTwiceIsNumbered() {
        assertEqual(List.of("route:/orders GET", "route:/orders GET #2"), ids(orders("list"), orders("list")));
        String south = "route:/orders GET custom \"com.example.Tenant\" handler \"com.example.South.list\"";
        assertEqual(List.of(south, south + " #2"), ids(tenant("South"), tenant("South")));
    }

    @Test
    void onlyTheApplicationsRoutesAreKeptUnlessAllAreAskedFor() {
        Route error = new Route("ANY", "/error", NONE, NONE, NONE, NONE, null, null, "org.example.Errors", "error", NONE,
                "org.example.Errors", null, null, false);
        assertEqual(List.of("route:/orders GET"), ids(error, orders("list")));
        assertEqual(List.of("route:/error ANY", "route:/orders GET"),
                drawn(Include.ALL, error, orders("list")).entities().stream().map(Entity::id).toList());
    }

    @Test
    void theMetadataSaysWhichRoutesAreMissing() {
        Extraction application = drawn(Include.APPLICATION);
        assertEqual("api/v0", application.schema());
        assertEqual("application", application.metadata().string("include"));
        String limitations = application.metadata().array("limitations").toString();
        for (String missing : List.of("RouterFunction", "view controllers", "servlets", "WebFlux", "Lifecycle", "runner", "management.server.port",
                "DispatcherServlet", "server.servlet.context-path", "spring.mvc.servlet.path", "imported from other packages",
                "inputs.include")) {
            assertTrue(limitations.contains(missing), missing + ": " + limitations);
        }
        Extraction all = drawn(Include.ALL);
        assertEqual("all", all.metadata().string("include"));
        assertTrue(!all.metadata().array("limitations").toString().contains("inputs.include"), "nothing is left out");
    }

    @Test
    void theMetadataKeepsWhatAnEarlierStagePutThere() {
        String limitation = "The gateway's own routes aren't read.";
        Stage<RouteTable> gateway = new Stage<>("gateway", table -> table.extraction().metadata(new JsonObject()
                .with("gateway", "shop").with("limitations", JsonArray.ofStrings(List.of(limitation)))));
        JsonObject metadata = SpringRoutes.compose(List.of(), SpringRoutes.defaults()
                .after(SpringRoutes.STAGE_ROUTES, gateway)).metadata();
        assertEqual("shop", metadata.string("gateway"));
        assertEqual("application", metadata.string("include"));
        assertTrue(metadata.array("limitations").contains(JsonString.of(limitation)), metadata.toString());
    }
}
