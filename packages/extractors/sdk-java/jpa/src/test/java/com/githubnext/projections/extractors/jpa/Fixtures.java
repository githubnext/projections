package com.githubnext.projections.extractors.jpa;

import com.githubnext.projections.extractor.Extractor;
import com.githubnext.projections.extractor.Summaries;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonValue;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.PrintStream;
import java.io.UncheckedIOException;
import java.net.URISyntaxException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Comparator;
import java.util.Map;
import java.util.stream.Stream;

/**
 * The library's test fixtures ({@code src/test/resources/jpa/fixtures}) and how the tests run an extractor over them.
 */
public final class Fixtures {
    private Fixtures() {}

    /**
     * The fixtures' directory.
     *
     * @return its path
     */
    public static Path directory() {
        try {
            return Path.of(Fixtures.class.getResource("/jpa/fixtures/cases.json").toURI()).getParent();
        } catch (URISyntaxException unexpected) {
            throw new IllegalStateException(unexpected);
        }
    }

    /**
     * The fixture file {@code relative} as JSON.
     *
     * @param relative its path in the fixtures' directory
     * @return its JSON
     */
    public static JsonValue json(String relative) {
        return Json.parse(text(relative));
    }

    /**
     * The fixture file {@code relative}'s text.
     *
     * @param relative its path in the fixtures' directory
     * @return its text
     */
    public static String text(String relative) {
        try {
            return Files.readString(directory().resolve(relative));
        } catch (IOException unreadable) {
            throw new UncheckedIOException(unreadable);
        }
    }

    /**
     * The request of a {@code jpa-schema} definition {@code schema} with {@code inputs}, examining a materialized copy
     * of the fixtures' {@code revisions/<revision>}.
     *
     * @param revision the revision's directory name
     * @param inputs the definition's inputs
     * @return the request's JSON
     */
    public static String request(String revision, JsonValue inputs) {
        return request(directory().resolve("revisions").resolve(revision), inputs);
    }

    /**
     * The request of a {@code jpa-schema} definition {@code schema} with {@code inputs}, examining a materialized
     * revision at {@code root}.
     *
     * @param root the revision's directory
     * @param inputs the definition's inputs
     * @return the request's JSON
     */
    public static String request(Path root, JsonValue inputs) {
        String directory = Json.quote(root.toAbsolutePath().toString());
        return "{\"protocolVersion\":0,\"projection\":{\"id\":\"schema\",\"definition\":"
                + "{\"id\":\"schema\",\"extractor\":\"jpa-schema\",\"inputs\":" + Json.write(inputs) + "}},"
                + "\"repository\":{\"mode\":\"materialized\",\"root\":" + directory + ",\"checkout\":" + directory + ","
                + "\"revision\":{\"kind\":\"working-tree\",\"ref\":\"working-tree\","
                + "\"commit\":\"0000000000000000000000000000000000000000\",\"dirty\":false}},"
                + "\"capabilities\":{\"trusted\":false,\"network\":false}}";
    }

    /**
     * What {@code extract} writes on stdout for {@code request}, as the extractor process does.
     *
     * @param extract the extractor
     * @param request the request's JSON
     * @return its stdout
     */
    public static String run(Extractor.Extract extract, String request) {
        ByteArrayOutputStream stdout = new ByteArrayOutputStream();
        PrintStream stderr = new PrintStream(new ByteArrayOutputStream(), true, StandardCharsets.UTF_8);
        ByteArrayInputStream stdin = new ByteArrayInputStream(request.getBytes(StandardCharsets.UTF_8));
        Extractor.run(extract, stdin, stdout, stderr, Summaries.SDK);
        return stdout.toString(StandardCharsets.UTF_8);
    }

    /**
     * A revision of its own in a new temporary directory, holding {@code files} (their paths and texts); delete it with
     * {@link #delete}.
     *
     * @param files each file's path, relative to the revision, and its text
     * @return the revision's directory
     */
    public static Path revision(Map<String, String> files) {
        try {
            Path root = Files.createTempDirectory("jpa-revision").toRealPath();
            for (Map.Entry<String, String> file : files.entrySet()) {
                Path path = root.resolve(file.getKey());
                Files.createDirectories(path.getParent());
                Files.writeString(path, file.getValue());
            }
            return root;
        } catch (IOException unwritable) {
            throw new UncheckedIOException(unwritable);
        }
    }

    /**
     * Deletes {@code root}, a revision {@link #revision} wrote, and everything in it.
     *
     * @param root the revision's directory
     */
    public static void delete(Path root) {
        try (Stream<Path> paths = Files.walk(root)) {
            for (Path path : paths.sorted(Comparator.reverseOrder()).toList()) {
                Files.delete(path);
            }
        } catch (IOException undeletable) {
            throw new UncheckedIOException(undeletable);
        }
    }

    /**
     * What the built-in writes on stdout for {@code request}.
     *
     * @param request the request's JSON
     * @return its stdout
     */
    public static String run(String request) {
        return run(given -> JpaSchema.extract(given, JpaSchema::defaults), request);
    }
}
