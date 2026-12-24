package com.githubnext.projections.extractors.spring;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.CanonicalJson;
import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonValue;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * The live path writes what the Rust {@code spring-di} wrote, byte for byte, for each case in
 * {@code fixtures/live.json}: a revision whose build, {@code javac} and {@code java} are POSIX shell scripts that answer
 * as the real tools do (a build that fails or reports a classpath, a helper that fails, diagnoses or writes a bean
 * model), run as the extractor process with them on its PATH or in its {@code JAVA_HOME}. The revision's directory is
 * {@code <root>} in each golden ({@code fixtures/goldens/live}). A case marked {@code sdk-words} fails with an error the
 * SDKs summarize in their own words, and one marked {@code summary}, which runs the real {@code javac}, is compared by
 * its summary alone, since the rest names where each built-in keeps the helper's sources.
 */
public final class LiveTest {
    /** What the Java SDK's summary of an error the extractor didn't report in its own words is, for these cases. */
    private static final String SDK_WORDS = "The extractor failed with java.lang.IllegalStateException";

    /** What the Rust SDK's is. */
    private static final String RUST_WORDS = "The extractor failed";

    @Test
    void everyCaseWritesWhatTheRustBuiltInWrote() throws Exception {
        if (ToolErrors.WINDOWS) {
            return;
        }
        Path scratch = LiveRuns.directory("spring-live");
        Path jdk = Path.of(System.getProperty("java.home"), "bin");
        List<String> differing = new ArrayList<>();
        for (JsonValue value : (JsonArray) Fixtures.json("live.json")) {
            JsonObject testCase = (JsonObject) value;
            String name = testCase.string("name");
            Path root = Files.createDirectories(scratch.resolve(name));
            LiveRuns.write(testCase.object("files"), root);
            Path path = "jdk".equals(testCase.string("path")) ? jdk : root.resolve("bin");
            Path javaHome = testCase.string("javaHome") == null ? null : root.resolve(testCase.string("javaHome"));
            String written = LiveRuns.run(testCase.get("inputs"), root, path, javaHome).replace(root.toString(), "<root>");
            String golden = Fixtures.text("goldens/live/" + name + ".json").strip();
            if (!matches(testCase.string("compare"), golden, written)) {
                differing.add(name + ": " + written);
            }
        }
        assertTrue(differing.isEmpty(), "differ from their goldens:\n" + String.join("\n", differing));
        LiveRuns.remove(scratch);
    }

    /** Whether {@code written} is the {@code golden}, as the case's {@code compare} says to compare them. */
    private static boolean matches(String compare, String golden, String written) {
        JsonObject expected = (JsonObject) Json.parse(golden);
        JsonObject actual = (JsonObject) Json.parse(written);
        if ("summary".equals(compare)) {
            return expected.object("failure").get("summary").equals(actual.object("failure").get("summary"));
        } else if ("sdk-words".equals(compare)) {
            assertEqual(RUST_WORDS, expected.object("failure").string("summary"));
            return SDK_WORDS.equals(actual.object("failure").string("summary"))
                    && actual.object("failure").get("first") == null;
        } else {
            return golden.equals(CanonicalJson.write(actual));
        }
    }
}
