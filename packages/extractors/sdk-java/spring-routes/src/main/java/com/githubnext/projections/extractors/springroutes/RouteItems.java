package com.githubnext.projections.extractors.springroutes;

import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNull;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractor.schema.Confidence;
import com.githubnext.projections.extractor.schema.Entity;
import com.githubnext.projections.extractor.schema.Evidence;
import com.githubnext.projections.extractor.schema.Location;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;

/** How routes are drawn, as the {@code api/v0} entities of other route extractors are. */
final class RouteItems {
    private RouteItems() {}

    /**
     * An entity for each of the routes. Its ID is the shortest that no other handler's route may have; when code registers
     * a handler twice for the same requests, the second one's is numbered.
     */
    static void draw(RouteTable table) {
        Map<String, Set<String>> handlers = new HashMap<>();
        for (Route route : table.routes()) {
            ids(route).forEach(id -> handlers.computeIfAbsent(id, one -> new HashSet<>()).add(handler(route)));
        }
        Set<String> drawn = new HashSet<>();
        for (Route route : table.routes()) {
            String id = ids(route).stream().filter(one -> handlers.get(one).size() == 1).findFirst().orElseThrow();
            String unique = id;
            for (int number = 2; !drawn.add(unique); number++) {
                unique = id + " #" + number;
            }
            table.extraction().entities().add(entity(route, unique));
        }
    }

    /**
     * What may be the route's ID, the shortest first: what its mapping asks, then its handler too, then that one's
     * parameters, which overloads differ in. One under a condition of the application's own always has its handler, as
     * the next may be under another that reads the same.
     */
    private static List<String> ids(Route route) {
        String id = id(route);
        String name = route.handlerClass() + "." + route.handlerMethod();
        List<String> ids = List.of(id, id + " handler " + Json.quote(name), id + " handler " + Json.quote(handler(route)));
        return route.customCondition() == null ? ids : ids.subList(1, ids.size());
    }

    private static String handler(Route route) {
        return route.handlerClass() + "." + route.handlerMethod() + "(" + String.join(", ", route.parameterTypes()) + ")";
    }

    /**
     * All that the mapping asks of a request, whether or not another route has the same method and path, so that the ID
     * stays the same when one is added. Each condition is written as JSON, so that two that differ never read the same,
     * except for the application's own. That is its class alone, as what it says may be new in every run.
     */
    private static String id(Route route) {
        return "route:" + route.path() + " " + route.method()
                + quoted(" consumes ", route.consumes()) + quoted(" produces ", route.produces())
                + quoted(" params ", route.params()) + quoted(" headers ", route.headers())
                + (route.version() == null ? "" : " version " + Json.quote(route.version()))
                + (route.customCondition() == null ? "" : " custom " + Json.quote(route.customCondition().split(" ", 2)[0]));
    }

    private static String quoted(String name, List<String> texts) {
        return texts.isEmpty() ? "" : name + Json.write(JsonArray.ofStrings(texts));
    }

    private static String listed(String name, List<String> texts) {
        return texts.isEmpty() ? "" : name + String.join(", ", texts);
    }

    private static Entity entity(Route route, String id) {
        String controller = route.handlerClass().substring(route.handlerClass().lastIndexOf('.') + 1).replace('$', '.');
        String conditions = listed(" consumes ", route.consumes()) + listed(" produces ", route.produces())
                + listed(" params ", route.params()) + listed(" headers ", route.headers())
                + (route.version() == null ? "" : " version " + route.version())
                + (route.customCondition() == null ? "" : " custom " + route.customCondition());
        Entity entity = new Entity().id(id).kind("route").label(route.method() + " " + route.path())
                .confidence(Confidence.AUTHORITATIVE)
                .data(new JsonObject()
                        .with("signature", controller + "." + route.handlerMethod() + conditions)
                        .with("verbs", JsonArray.ofStrings(List.of(route.method())))
                        .with("path", route.path())
                        .with("consumes", JsonArray.ofStrings(route.consumes()))
                        .with("produces", JsonArray.ofStrings(route.produces()))
                        .with("params", JsonArray.ofStrings(route.params()))
                        .with("headers", JsonArray.ofStrings(route.headers()))
                        .with("version", orNull(route.version()))
                        .with("customCondition", orNull(route.customCondition()))
                        .with("controller", route.handlerClass())
                        .with("handler", route.handlerMethod())
                        .with("parameters", JsonArray.ofStrings(route.parameterTypes()))
                        .with("inheritedFrom", orNull(
                                route.declaringClass().equals(route.handlerClass()) ? null : route.declaringClass())));
        if (route.file() != null) {
            Evidence evidence = new Evidence().kind(SpringRoutes.EXTRACTOR).source(route.file());
            if (route.line() != null) {
                evidence.location(new Location().line(route.line()));
            }
            entity.evidence(List.of(evidence));
        }
        return entity;
    }

    private static JsonValue orNull(String text) {
        return text == null ? JsonNull.NULL : JsonString.of(text);
    }
}
