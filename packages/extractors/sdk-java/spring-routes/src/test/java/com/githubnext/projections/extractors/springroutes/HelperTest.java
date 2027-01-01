package com.githubnext.projections.extractors.springroutes;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertThrows;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonBoolean;
import com.githubnext.projections.extractor.json.JsonNull;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractors.spring.LiveRuns;
import java.io.IOException;
import java.net.URISyntaxException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import javax.tools.ToolProvider;

/** The helper this library ships, and how the library reads what it writes. */
public final class HelperTest {
    /** The file {@code name} beside {@code owner}, on disk, as the tests' classpath has it. */
    private static Path resource(Class<?> owner, String name) {
        try {
            return Path.of(owner.getResource(name).toURI());
        } catch (URISyntaxException unexpected) {
            throw new IllegalStateException(unexpected);
        }
    }

    @Test
    void theHelperIsJavaSourceUsingOnlyTheJdkTheApplicationsSpringAndTheLaunch() throws IOException {
        Path helper = resource(Helper.class, "helper");
        List<String> found = new ArrayList<>();
        try (Stream<Path> files = Files.walk(helper)) {
            files.filter(Files::isRegularFile).forEach(file -> found.add(helper.relativize(file).toString().replace('\\', '/')));
        }
        assertEqual(found.stream().sorted().toList(), Helper.SPRING_ROUTES.sources().stream().sorted().toList());
        for (String source : found) {
            for (String line : Files.readAllLines(helper.resolve(source))) {
                assertTrue(!line.startsWith("import ") || line.matches("import (java|org\\.springframework|projections\\.spring\\.launch)\\..*"),
                        source + ": " + line);
            }
        }
    }

    /** The helper's Json, compiled and run with this JDK, without Spring: the library reads back what it writes. */
    @Test
    void theLibraryReadsWhatTheHelperWrites() throws Exception {
        List<String> none = List.of();
        assertEqual(
                List.of(
                        new Route("POST", "/orders/{id:[a-z]+}", List.of("!text/plain", "application/json"),
                                List.of("application/xml"), List.of("!debug", "mode=full"), List.of("X-Level!=1"),
                                "1.2+", "com.example.Tenant [north]", "com.example.Shop$OrdersController", "place",
                                List.of("long", "java.lang.String[]"), "com.example.Orders",
                                "src/main/java/com/example/Orders.java", 12L, true),
                        new Route("ANY", "/", none, none, none, none, null, null, "com.example.Home", "home", none,
                                "com.example.Home", null, null, false),
                        new Route("ANY", "\"\\\n\t\u007f \u00e9 \u8a02\u55ae \ud83d\ude00 \ud83d", none, none, none, none,
                                null, null, "com.example.Home", "home", none, "com.example.Home", null, null, false)),
                Helper.read(written(), List.of("src/main/java/com/example/Orders.java"), file -> true));
    }

    /** A route as the helper writes it. */
    private static JsonObject route() {
        return (JsonObject) Json.parse("""
                {"method":"GET","path":"/orders","consumes":[],"produces":[],"params":[],"headers":[],"version":null,
                "customCondition":null,"handlerClass":"com.example.shop.Orders","handlerMethod":"list",
                "parameterTypes":[],"declaringClass":"com.example.shop.Orders","sourceFile":"Orders.java","line":7,
                "inProject":false,"application":true}""");
    }

    private static List<Route> read(JsonValue... routes) {
        return Helper.read(Json.write(new JsonArray(List.of(routes))), List.of(), file -> true);
    }

    @Test
    void aRouteThatIsNotAsTheHelperWritesItIsRefused() {
        JsonValue text = JsonString.of("a");
        JsonValue texts = JsonArray.ofStrings(List.of("a"));
        for (String name : route().keySet()) {
            List<JsonValue> right = switch (name) {
                case "consumes", "produces", "params", "headers", "parameterTypes" -> List.of(texts);
                case "version", "customCondition", "sourceFile" -> List.of(text, JsonNull.NULL);
                case "line" -> List.of(JsonNull.NULL);
                case "inProject", "application" -> List.of();
                default -> List.of(text);
            };
            JsonObject without = route();
            without.remove(name);
            refused(name, without);
            for (JsonValue value : List.of(text, texts, new JsonArray(List.of(JsonNull.NULL)), new JsonObject(),
                    JsonNumber.of(1.5), JsonNull.NULL)) {
                if (right.contains(value)) {
                    assertEqual(1, read(route().with(name, value)).size());
                } else {
                    refused(name, route().with(name, value));
                }
            }
        }
        assertThrows(IllegalArgumentException.class, () -> read(JsonNull.NULL));
        assertThrows(IllegalArgumentException.class, () -> Helper.read("{}", List.of(), file -> true));
    }

    /** Something else can write to the helper's standard output, past {@code System.out}: a logger, or the JVM. */
    @Test
    void whatIsNotJsonIsSaidToBeTheHelpersOutput() {
        assertEqual("The spring-routes helper did not write valid JSON", assertThrows(IllegalStateException.class,
                () -> Helper.read("Started App in 1.2 seconds\n[]", List.of(), file -> true)).getMessage());
    }

    private static void refused(String name, JsonObject route) {
        String said = assertThrows(IllegalArgumentException.class, () -> read(route)).getMessage();
        assertTrue(said.startsWith("A route's " + name + " must be "), name + ": " + said);
    }

    /** Spring registers a mapping without a path at the empty path and at "/". */
    @Test
    void aMappingWithoutAPathIsOneRoute() {
        assertEqual(List.of("/", "/orders"), read(route().with("path", ""), route().with("path", "/"), route())
                .stream().map(Route::path).toList());
        // Another handler's "/" is another route, and an empty path alone isn't lost.
        assertEqual(List.of("/ home", "/ list"),
                read(route().with("path", "").with("handlerMethod", "home"), route().with("path", ""),
                        route().with("path", "/")).stream().map(route -> route.path() + " " + route.handlerMethod()).toList());
    }

    /** The file found for {@code route}'s handler in an application whose project is the directory {@code a}. */
    private static String file(JsonObject route, String... files) {
        return Helper.read(Json.write(new JsonArray(List.of(route))), List.of(files), file -> file.startsWith("a/"))
                .get(0).file();
    }

    /** The file found for a handler of {@link #route}'s controller that {@code type} declares, compiled from {@code source}. */
    private static String file(String type, String source, String... files) {
        return file(route().with("declaringClass", type).with("sourceFile", source), files);
    }

    @Test
    void aHandlersFileIsTheOneInItsPackagesDirectory() {
        String type = "com.example.shop.Orders$Nested";
        assertEqual("web/src/main/java/com/example/shop/Orders.java", file(type, "Orders.java", "Orders.java",
                "web/src/main/java/com/example/Orders.java", "web/src/main/java/com/example/shop/Orders.java",
                "web/src/main/java/com/example/shop/PastOrders.java"));
        assertEqual("com/example/shop/Orders.java", file(type, "Orders.java", "com/example/shop/Orders.java"));
        assertEqual("Orders.java", file("Orders", "Orders.java", "Orders.java"));
        // Two may be it, or the only one of its name is another package's.
        assertEqual(null, file(type, "Orders.java", "a/com/example/shop/Orders.java", "b/com/example/shop/Orders.java"));
        assertEqual(null, file(type, "Orders.java", "src/main/java/com/example/Orders.java"));
        assertEqual(null, file(type, "Orders.java", "src/main/java/telecom/example/shop/Orders.java"));
        assertEqual(null, file(type, "Orders.java"));
    }

    /** Kotlin's convention leaves out the directories of the package that all of a source root's files share. */
    @Test
    void aKotlinFileMayLeaveOutTheStartOfItsPackage() {
        String type = "com.example.shop.Orders";
        String root = "src/main/kotlin/";
        for (String directory : List.of("com/example/shop/", "example/shop/", "shop/", "")) {
            assertEqual(root + directory + "Orders.kt", file(type, "Orders.kt", root + directory + "Orders.kt", root + "billing/Orders.kt"));
            assertEqual(null, file(type, "Orders.java", root + (directory.startsWith("com") ? "org/" : directory) + "Orders.java"));
        }
        // Two may be it, however much each leaves out, if anything.
        assertEqual(null, file(type, "Orders.kt", "a/" + root + "shop/Orders.kt", "b/" + root + "com/example/shop/Orders.kt"));
        assertEqual(null, file(type, "Orders.kt", "a/" + root + "shop/Orders.kt", "b/" + root + "shop/Orders.kt"));
        assertEqual(null, file(type, "Orders.kt", "a/" + root + "shop/Orders.kt", "b/" + root + "Orders.kt"));
        // What is left out is a part of the application's packages, so the file isn't that of a library's class.
        assertEqual(root + "base/Crud.kt", file("com.example.base.Crud", "Crud.kt", root + "base/Crud.kt"));
        assertEqual(null, file("org.library.base.Crud", "Crud.kt", root + "base/Crud.kt"));
        assertEqual(null, file(route().with("sourceFile", "Orders.kt").with("application", JsonBoolean.FALSE), root + "shop/Orders.kt"));
    }

    /** Another project may have a class of the same name, and the application's own file may not be in the revision. */
    @Test
    void aClassThatTheApplicationsProjectCompilesIsInThatProject() {
        JsonObject compiled = route().with("sourceFile", "Orders.kt").with("inProject", JsonBoolean.TRUE);
        String own = "a/src/main/kotlin/shop/Orders.kt";
        String another = "b/src/main/kotlin/com/example/shop/Orders.kt";
        assertEqual(own, file(compiled, own, another));
        assertEqual(null, file(compiled, another));
        assertEqual(null, file(compiled, own, "a/src/main/kotlin/com/example/shop/Orders.kt"));
        // One that it doesn't compile may be in any project, such as another module of the same build.
        assertEqual(another, file(compiled.with("inProject", JsonBoolean.FALSE), another));
    }

    /** What the helper's Json writes, in ASCII, whatever encoding stdout has. */
    private static String written() throws Exception {
        Path output = LiveRuns.directory("spring-routes-check");
        Path sources = resource(Helper.class, "helper/projections/spring/routes");
        assertEqual(0, ToolProvider.getSystemJavaCompiler().run(null, null, null, "--release", "17", "-d", output.toString(),
                sources.resolve("Route.java").toString(), sources.resolve("Json.java").toString(),
                resource(HelperTest.class, "/spring-routes/JsonCheck.java").toString()));
        Process run = new ProcessBuilder(Path.of(System.getProperty("java.home"), "bin", "java").toString(), "-cp",
                output.toString(), "projections.spring.routes.JsonCheck")
                .redirectError(ProcessBuilder.Redirect.INHERIT).start();
        String written = new String(run.getInputStream().readAllBytes(), StandardCharsets.US_ASCII);
        assertEqual(0, run.waitFor());
        LiveRuns.remove(output);
        return written;
    }
}
