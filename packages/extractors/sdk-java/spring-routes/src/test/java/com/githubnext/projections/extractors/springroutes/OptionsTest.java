package com.githubnext.projections.extractors.springroutes;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertThrows;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.ExtractorFailedException;
import com.githubnext.projections.extractor.Request;
import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractors.spring.BuildTool;
import com.githubnext.projections.extractors.spring.Fixtures;
import com.githubnext.projections.extractors.spring.Include;
import com.githubnext.projections.extractors.spring.LaunchOptions;
import com.githubnext.projections.extractors.spring.LiveRuns;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Map;

/** The definition's inputs, and what an extraction reads without starting an application. */
public final class OptionsTest {
    private static Request request(String inputs, boolean trusted) {
        return Request.read(Fixtures.request(Json.parse(inputs), trusted));
    }

    private static SpringRoutesOptions read(String inputs) {
        return SpringRoutesOptions.read(request(inputs, true));
    }

    @Test
    void theInputsAreTheLaunchsAndWhichRoutesToKeep() {
        assertEqual(new SpringRoutesOptions(null, Include.APPLICATION, LaunchOptions.defaults()), read("{}"));
        assertEqual(SpringRoutesOptions.defaults(), read("{\"include\":null,\"project\":null}"));
        assertEqual(new SpringRoutesOptions(null, Include.ALL, new LaunchOptions("app", BuildTool.MAVEN, "com.example.App",
                        Map.of("app.mode", "x"), List.of("eu"))),
                read("{\"project\":\"app\",\"build\":\"maven\",\"include\":\"all\",\"mainClass\":\"com.example.App\","
                        + "\"properties\":{\"app.mode\":\"x\"},\"profiles\":[\"eu\"]}"));
        // With a snapshot no application is started, so nothing else is read.
        assertEqual(new SpringRoutesOptions("routes.json", Include.APPLICATION, LaunchOptions.defaults()),
                read("{\"snapshot\":\"routes.json\",\"include\":\"some\",\"project\":3}"));
    }

    @Test
    void whichRoutesToKeepAndTheLaunchAreNeeded() {
        assertThrows(NullPointerException.class, () -> new SpringRoutesOptions(null, null, LaunchOptions.defaults()));
        assertThrows(NullPointerException.class, () -> new SpringRoutesOptions(null, Include.ALL, null));
    }

    @Test
    void anInvalidInputFailsSayingWhichAndHow() {
        String include = "inputs.include isn't a selection of routes: set it to application or all."
                + " First: inputs.include must be application or all";
        String snapshot = "inputs.snapshot isn't a file: set it to the path of a saved extraction, relative to the project."
                + " First: inputs.snapshot must be a nonempty string";
        for (String[] invalid : new String[][] {
            {"{\"include\":\"some\"}", include}, {"{\"include\":[\"all\"]}", include},
            {"{\"snapshot\":\"\"}", snapshot}, {"{\"snapshot\":null}", snapshot}, {"{\"snapshot\":3}", snapshot},
            {"{\"build\":\"ant\"}", "inputs.build isn't a build spring-routes runs: set it to gradle or maven."
                    + " First: inputs.build must be gradle or maven, not ant"}}) {
            assertEqual(invalid[1], assertThrows(ExtractorFailedException.class, () -> read(invalid[0])).getMessage());
        }
    }

    @Test
    void startingTheApplicationNeedsTrustBeforeItsInputsAreRead() {
        String refused = assertThrows(IllegalStateException.class,
                () -> SpringRoutes.extract(request("{\"project\":3}", false), SpringRoutes::defaults)).getMessage();
        assertTrue(refused.contains("--trust"), refused);
    }

    @Test
    void aWrongCompositionFailsBeforeTheApplicationIsLookedFor() {
        assertThrows(IllegalStateException.class, () -> SpringRoutes.extract(request("{\"project\":\"missing\"}", true),
                options -> SpringRoutes.defaults(options).without("missing")));
    }

    @Test
    void aRevisionWithoutTheProjectOrTheSnapshotHasNoRoutes() {
        for (String inputs : List.of("{\"project\":\"missing\"}", "{\"snapshot\":\"missing.json\"}")) {
            JsonObject written = (JsonObject) Json.parse(Fixtures.run(
                    request -> SpringRoutes.extract(request, SpringRoutes::defaults),
                    Fixtures.request(Json.parse(inputs), inputs.contains("project"))));
            assertEqual("api/v0", written.string("schema"));
            assertEqual("absent", written.string("presence"));
            assertEqual(0, written.array("entities").size());
        }
    }

    /** What an untrusted run writes for the snapshot {@code text}. */
    private static JsonObject snapshot(String text) throws Exception {
        Path revision = LiveRuns.directory("spring-routes-snapshot");
        Files.writeString(revision.resolve("routes.json"), text);
        JsonObject written = (JsonObject) Json.parse(Fixtures.run(
                request -> SpringRoutes.extract(request, SpringRoutes::defaults),
                Fixtures.request(Json.parse("{\"snapshot\":\"routes.json\"}"), false, revision)));
        LiveRuns.remove(revision);
        return written;
    }

    @Test
    void aSnapshotIsTheExtractionAsItWasSaved() throws Exception {
        String saved = """
                {"protocolVersion": 0, "schema": "api/v0", "entities": [{"id": "route:/orders GET", "kind": "route",
                "label": "GET /orders", "data": {"limit": {"exactNumber": "9007199254740993"}}}], "relationships": [],
                "metadata": {"include": "all", "limit": {"~exactNumber": "12"}}}""";
        // As projections show --output writes it, with a field of the runner's own.
        String document = """
                {"format": "projections.extraction", "version": 0, "projection": {"id": "routes"}, "extraction": %s,
                "provenance": {}, "digest": ""}""".formatted(saved.replace("\"metadata\"", "\"correspondence\": {}, \"metadata\""));
        if (Fixtures.readsRefused() != null) {
            assertTrue(snapshot(saved).toString().contains(Fixtures.readsRefused()), "the platform's refusal is reported");
            return;
        }
        for (String text : List.of(saved, document, "\ufeff" + saved)) {
            assertEqual(((JsonObject) Json.parse(saved)).with("presence", "present"), snapshot(text));
        }
        // An extractor writes its warnings beside the extraction.
        String warned = saved.replace("\"relationships\": [],", "\"relationships\": [], \"presence\": \"present\", \"warnings\":"
                + " [{\"message\": \"Slow to read\", \"path\": \"Orders.java\", \"line\": 3, \"code\": \"W1\"}],");
        assertEqual(Json.parse(warned), snapshot(warned));
        for (String broken : List.of("", "[]", document.replace("projections.extraction", "projections.comparison"),
                document.replace("\"version\": 0", "\"version\": 1"), document.replace("\"extraction\":", "\"after\":"),
                saved.replace("api/v0", "graph/v0"),
                saved.replace("\"protocolVersion\": 0", "\"protocolVersion\": 1"), saved.replace("\"entities\"", "\"items\""),
                saved.replace("\"relationships\": [],", ""), saved.replace("\"kind\": \"route\",", ""))) {
            JsonObject failure = snapshot(broken).object("failure");
            assertEqual("The snapshot can't be read: fix the file inputs.snapshot names, or save the extraction again",
                    failure.string("summary"));
            assertTrue(failure.object("first").toString().contains("routes.json"), broken + ": " + failure);
        }
    }
}
