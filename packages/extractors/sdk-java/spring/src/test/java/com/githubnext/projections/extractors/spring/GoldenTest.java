package com.githubnext.projections.extractors.spring;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.CanonicalJson;
import com.githubnext.projections.extractor.Extractor;
import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonBoolean;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonValue;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;

/**
 * The library writes what the Rust {@code spring-di} wrote, byte for byte, for each case in {@code fixtures/cases.json}:
 * its extraction, or its failure report. Each golden in {@code fixtures/goldens} is the Rust extractor's stdout for the
 * case, which writes objects' members in order of name; the library's stdout is compared in that order, as the
 * canonical JSON the Engine hashes (RFC 8785), which the golden already is.
 */
public final class GoldenTest {
    /** The cases whose failure the SDKs summarize in their own words: Java names the exception's type. */
    private static final List<String> SDK_WORDS = List.of("untrusted");

    /**
     * The cases whose snapshot lists its items out of order: Rust writes them as the snapshot lists them, the Java SDK
     * in order of ID, as the runner reads both.
     */
    private static final List<String> ITEMS_AS_GIVEN = List.of("snapshot");

    @Test
    void everyCaseWritesWhatTheRustBuiltInWrote() {
        List<String> differing = new ArrayList<>();
        int compared = 0;
        for (JsonValue value : (JsonArray) Fixtures.json("cases.json")) {
            JsonObject testCase = (JsonObject) value;
            String name = testCase.string("name");
            if (SDK_WORDS.contains(name)) {
                continue;
            }
            String golden = Fixtures.text("goldens/" + name + ".json").strip();
            assertEqual(golden, CanonicalJson.write(Json.parse(golden)));
            if (ITEMS_AS_GIVEN.contains(name)) {
                golden = CanonicalJson.write(inOrderOfId((JsonObject) Json.parse(golden)));
            }
            String written = Fixtures.run(extractor(testCase), request(testCase));
            if (!golden.equals(CanonicalJson.write(Json.parse(written)))) {
                differing.add(name + ": " + written);
            }
            compared++;
        }
        assertTrue(differing.isEmpty(), "differ from their goldens:\n" + String.join("\n", differing));
        assertTrue(compared > SDK_WORDS.size(), "no case was compared");
    }

    @Test
    void aFailureTheSdksSummarizeInTheirOwnWordsSaysTheSame() {
        JsonObject testCase = (JsonObject) Json.parse("{\"inputs\":{\"project\":\"app\"},\"trusted\":false}");
        JsonObject report = (JsonObject) Json.parse(Fixtures.run(extractor(testCase), request(testCase)));
        JsonObject golden = (JsonObject) Fixtures.json("goldens/untrusted.json");
        assertEqual(golden.get("protocolVersion"), report.get("protocolVersion"));
        assertEqual("The extractor failed with java.lang.IllegalStateException", report.object("failure").string("summary"));
    }

    @Test
    void aSnapshotThatIsNotJsonFailsNamingIt() {
        JsonObject testCase = (JsonObject) Json.parse("{\"inputs\":{\"snapshot\":\"broken.snapshot\"}}");
        JsonObject failure = ((JsonObject) Json.parse(Fixtures.run(extractor(testCase), request(testCase)))).object("failure");
        assertEqual(
                "The bean snapshot can't be read: fix the file inputs.snapshot names, or export it again",
                failure.string("summary"));
        assertEqual("broken.snapshot", failure.object("first").string("path"));
        assertTrue(
                failure.object("first").string("message").startsWith("Cannot read JSON input broken.snapshot: "),
                failure.toString());
    }

    /** {@code extraction} with its entities and relationships in order of ID, by UTF-16 code unit. */
    private static JsonObject inOrderOfId(JsonObject extraction) {
        for (String items : List.of("entities", "relationships")) {
            extraction.array(items).sort(Comparator.comparing(item -> ((JsonObject) item).string("id")));
        }
        return extraction;
    }

    private static Extractor.Extract extractor(JsonObject testCase) {
        String model = testCase.string("model");
        return request -> SpringDi.extract(request, SpringDi::defaults, Fixtures.source(model == null ? "empty.json" : model));
    }

    private static String request(JsonObject testCase) {
        return Fixtures.request(testCase.get("inputs"), !JsonBoolean.FALSE.equals(testCase.get("trusted")));
    }
}
