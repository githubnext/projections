package projections.spring.routes;

import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/** Writes routes as JSON, which the JDK alone can't. */
final class Json {
    private Json() {}

    /** An array of objects, whose members have the names of {@link Route}'s components. */
    static String write(List<Route> routes) {
        return routes.stream().map(Json::object).collect(Collectors.joining(",", "[", "]"));
    }

    private static String object(Route route) {
        return Stream.of(
                member("method", text(route.method())),
                member("path", text(route.path())),
                member("consumes", texts(route.consumes())),
                member("produces", texts(route.produces())),
                member("params", texts(route.params())),
                member("headers", texts(route.headers())),
                member("version", text(route.version())),
                member("customCondition", text(route.customCondition())),
                member("handlerClass", text(route.handlerClass())),
                member("handlerMethod", text(route.handlerMethod())),
                member("parameterTypes", texts(route.parameterTypes())),
                member("declaringClass", text(route.declaringClass())),
                member("sourceFile", text(route.sourceFile())),
                member("line", String.valueOf(route.line())),
                member("inProject", String.valueOf(route.inProject())),
                member("application", String.valueOf(route.application())))
                .collect(Collectors.joining(",", "{", "}"));
    }

    private static String member(String name, String value) {
        return text(name) + ":" + value;
    }

    private static String texts(List<String> values) {
        return values.stream().map(Json::text).collect(Collectors.joining(",", "[", "]"));
    }

    /** ASCII alone, which is the same in whatever encoding the JVM gives stdout. */
    private static String text(String value) {
        if (value == null) return "null";
        return value.chars().mapToObj(character -> character < ' ' || character > '~' || character == '"' || character == '\\'
                ? String.format("\\u%04x", character) : String.valueOf((char) character))
                .collect(Collectors.joining("", "\"", "\""));
    }
}
