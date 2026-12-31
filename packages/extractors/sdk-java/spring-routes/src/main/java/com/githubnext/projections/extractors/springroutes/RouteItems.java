package com.githubnext.projections.extractors.springroutes;

import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNull;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractor.schema.Confidence;
import com.githubnext.projections.extractor.schema.Entity;
import com.githubnext.projections.extractor.schema.Evidence;
import com.githubnext.projections.extractor.schema.Location;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/** How routes are drawn, as the {@code api/v0} entities of other route extractors are. */
final class RouteItems {
    private RouteItems() {}

    /**
     * An entity for each of the routes. All that the mapping asks of a request is in its ID, whether or not another
     * route has the same method and path, so that the ID stays the same when one is added. Two that nothing in their
     * IDs tells apart are numbered.
     */
    static void draw(RouteTable table) {
        Set<String> ids = new HashSet<>();
        for (Route route : table.routes()) {
            String conditions = listed(" consumes ", route.consumes()) + listed(" produces ", route.produces())
                    + listed(" params ", route.params()) + listed(" headers ", route.headers())
                    + (route.version() == null ? "" : " version " + route.version())
                    + (route.customCondition() == null ? "" : " custom " + route.customCondition());
            String id = "route:" + route.path() + " " + route.method() + conditions;
            String unique = id;
            for (int number = 2; !ids.add(unique); number++) {
                unique = id + " #" + number;
            }
            table.extraction().entities().add(entity(route, unique, conditions));
        }
    }

    private static String listed(String name, List<String> texts) {
        return texts.isEmpty() ? "" : name + String.join(", ", texts);
    }

    private static Entity entity(Route route, String id, String conditions) {
        String controller = route.handlerClass().substring(route.handlerClass().lastIndexOf('.') + 1).replace('$', '.');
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
