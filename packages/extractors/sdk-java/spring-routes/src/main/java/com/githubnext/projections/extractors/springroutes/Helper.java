package com.githubnext.projections.extractors.springroutes;

import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonBoolean;
import com.githubnext.projections.extractor.json.JsonNull;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractors.spring.LaunchHelper;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import java.util.stream.Collectors;
import java.util.stream.IntStream;

/** The helper that starts the application and writes its routes, and how they are read back. */
final class Helper {
    static final LaunchHelper SPRING_ROUTES = new LaunchHelper(SpringRoutes.EXTRACTOR, Helper.class, "helper/",
            List.of("projections/spring/routes/Extractor.java", "projections/spring/routes/Json.java",
                    "projections/spring/routes/Route.java", "projections/spring/routes/RouteReader.java",
                    "projections/spring/routes/StartedApplication.java"),
            "projections.spring.routes.Extractor");

    private Helper() {}

    /**
     * The routes that the helper wrote, each with the one of {@code files} that declares its handler. A class that the
     * application's project compiled is looked for only among those {@code inProject}: another project of the
     * repository may have one of the same name.
     *
     * @throws IllegalStateException when {@code written} isn't JSON
     * @throws IllegalArgumentException when it isn't what the helper writes, saying which part
     */
    static List<Route> read(String written, List<String> files, Predicate<String> inProject) {
        JsonValue parsed;
        try {
            parsed = Json.parse(written);
        } catch (IllegalArgumentException invalid) {
            throw new IllegalStateException("The spring-routes helper did not write valid JSON", invalid);
        }
        if (!(parsed instanceof JsonArray values)) {
            throw new IllegalArgumentException("The routes must be an array");
        }
        Map<String, List<String>> named = files.stream().collect(
                Collectors.groupingBy(file -> file.substring(file.lastIndexOf('/') + 1)));
        List<Route> routes = new ArrayList<>();
        for (JsonValue value : values) {
            if (!(value instanceof JsonObject route)) {
                throw new IllegalArgumentException("A route must be an object");
            }
            if (text(route, "path").isEmpty()) {
                route = new JsonObject(route).with("path", "/");
                if (values.contains(route)) {
                    continue;
                }
            }
            routes.add(route(route, named, inProject));
        }
        return routes;
    }

    private static Route route(JsonObject route, Map<String, List<String>> files, Predicate<String> inProject) {
        String handlerClass = text(route, "handlerClass");
        String declaringClass = text(route, "declaringClass");
        String source = textOrNull(route, "sourceFile");
        boolean application = flag(route, "application");
        Predicate<String> candidate = flag(route, "inProject") ? inProject : file -> true;
        String file = source == null ? null : file(directory(declaringClass) + source,
                application ? directory(handlerClass) : "",
                files.getOrDefault(source, List.of()).stream().filter(candidate).toList());
        return new Route(text(route, "method"), text(route, "path"), texts(route, "consumes"), texts(route, "produces"),
                texts(route, "params"), texts(route, "headers"), textOrNull(route, "version"),
                textOrNull(route, "customCondition"), handlerClass, text(route, "handlerMethod"),
                texts(route, "parameterTypes"), declaringClass, file, line(route), application);
    }

    /** The directory of {@code type}'s package, with a slash at the end. */
    private static String directory(String type) {
        return type.substring(0, type.lastIndexOf('.') + 1).replace('.', '/');
    }

    /**
     * The one of {@code files} at {@code path}, which is a class's file in the directory of its package; null when none
     * is, or several are.
     *
     * <p>A Kotlin source root may leave out the directories that all its packages start with. So a Kotlin file may also
     * be at {@code path} without the first directory, the first two, and so on, as long as {@code controller}, the
     * directory of the application's controller, starts with them too. The start of a library's packages isn't left out
     * there.
     */
    private static String file(String path, String controller, List<String> files) {
        List<String> endings = new ArrayList<>(List.of("/" + path));
        if (path.endsWith(".kt")) {
            IntStream.range(0, path.length())
                    .filter(at -> path.charAt(at) == '/' && controller.startsWith(path.substring(0, at + 1)))
                    .forEach(at -> endings.add("/kotlin" + path.substring(at)));
        }
        List<String> found = files.stream().filter(file -> endings.stream().anyMatch(("/" + file)::endsWith)).toList();
        return found.size() == 1 ? found.get(0) : null;
    }

    private static String text(JsonObject route, String name) {
        if (route.get(name) instanceof JsonString text) {
            return text.value();
        }
        throw mismatch(name, "a string");
    }

    private static String textOrNull(JsonObject route, String name) {
        return route.get(name) == JsonNull.NULL ? null : text(route, name);
    }

    private static List<String> texts(JsonObject route, String name) {
        if (route.get(name) instanceof JsonArray texts && texts.stream().allMatch(JsonString.class::isInstance)) {
            return texts.stream().map(text -> ((JsonString) text).value()).toList();
        }
        throw mismatch(name, "an array of strings");
    }

    private static Long line(JsonObject route) {
        JsonValue line = route.get("line");
        if (line == JsonNull.NULL) {
            return null;
        } else if (line instanceof JsonNumber number && number.isLong()) {
            return number.longValue();
        }
        throw mismatch("line", "a whole number or null");
    }

    private static boolean flag(JsonObject route, String name) {
        if (route.get(name) instanceof JsonBoolean flag) {
            return flag.value();
        }
        throw mismatch(name, "a boolean");
    }

    private static IllegalArgumentException mismatch(String name, String expected) {
        return new IllegalArgumentException("A route's " + name + " must be " + expected);
    }
}
