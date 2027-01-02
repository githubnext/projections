package com.githubnext.projections.extractor;

import static com.githubnext.projections.extractor.TestRunner.assertEqual;
import static com.githubnext.projections.extractor.TestRunner.assertThrows;
import static com.githubnext.projections.extractor.TestRunner.assertTrue;

import com.githubnext.projections.extractor.TestRunner.Test;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.schema.Entity;
import com.githubnext.projections.extractor.schema.Extraction;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/** The entry point, tools run through the request, pipelines and scope globs. */
final class ExtractorTest {
    static final String REQUEST = "{\"protocolVersion\":0,\"projection\":{\"id\":\"p\",\"definition\":{\"id\":\"p\"}},"
            + "\"repository\":{\"mode\":\"materialized\",\"root\":\"%s\",\"revision\":{\"kind\":\"commit\",\"ref\":\"HEAD\","
            + "\"commit\":\"0123456789abcdef0123456789abcdef01234567\",\"dirty\":false}},"
            + "\"capabilities\":{\"trusted\":true,\"network\":false}}";

    /** What one run of an extractor wrote, and its status. */
    private record Ran(int exit, JsonObject stdout, String stderr) {}

    private static Ran run(Extractor.Extract extract, Path root) {
        ByteArrayOutputStream stdout = new ByteArrayOutputStream();
        ByteArrayOutputStream stderr = new ByteArrayOutputStream();
        byte[] request = String.format(REQUEST, root.toString().replace("\\", "\\\\")).getBytes(StandardCharsets.UTF_8);
        int exit = Extractor.run(
                extract,
                new ByteArrayInputStream(request),
                stdout,
                new PrintStream(stderr, true, StandardCharsets.UTF_8),
                Summaries.SDK);
        return new Ran(exit, (JsonObject) Json.parse(stdout.toByteArray()), stderr.toString(StandardCharsets.UTF_8));
    }

    @Test
    void writesTheFinishedExtraction() throws Exception {
        Path root = Files.createTempDirectory("projections-java-sdk");
        Files.writeString(root.resolve("b.txt"), "");
        Files.writeString(root.resolve("a.txt"), "");
        Ran ran = run(request -> {
            Extraction extraction = new Extraction();
            for (String path : request.files()) {
                extraction.entities().add(new Entity().id("file:" + path).kind("file").label(path));
            }
            return extraction;
        }, root);
        assertEqual(0, ran.exit());
        assertEqual(
                "{\"protocolVersion\":0,\"schema\":\"graph/v0\",\"entities\":[{\"id\":\"file:a.txt\",\"kind\":\"file\",\"label\":\"a.txt\"},"
                        + "{\"id\":\"file:b.txt\",\"kind\":\"file\",\"label\":\"b.txt\"}],\"relationships\":[]}",
                ran.stdout().toJson());
    }

    @Test
    void writingAnExtractionLeavesItAsItWas() {
        Request request = Request.read(String.format(REQUEST, "/repo"));
        JsonObject data = new JsonObject().with("max", JsonNumber.of(Long.MAX_VALUE)).with("tag", new JsonObject().with("exactNumber", "12"));
        Extraction extraction = request.finish(new Extraction().entities(List.of(new Entity().id("a").kind("k").label("A").data(data))));
        String before = extraction.json().toJson();
        for (int time = 0; time < 2; time++) {
            ByteArrayOutputStream written = new ByteArrayOutputStream();
            request.write(extraction, written);
            JsonObject entity = (JsonObject) ((JsonObject) Json.parse(written.toByteArray())).array("entities").get(0);
            assertEqual(
                    "{\"max\":{\"exactNumber\":\"9223372036854775807\"},\"tag\":{\"~exactNumber\":\"12\"}}",
                    entity.object("data").toJson());
        }
        assertEqual(before, extraction.json().toJson());
    }

    @Test
    void reportsAnUncaughtExceptionInTheSdksWordsAlone() throws Exception {
        Ran ran = run(request -> {
            throw new IllegalStateException("token s3cr3t rejected");
        }, Files.createTempDirectory("projections-java-sdk"));
        assertEqual(1, ran.exit());
        assertEqual(
                "{\"summary\":\"The extractor failed with java.lang.IllegalStateException\",\"words\":"
                        + "[{\"id\":\"sdk.extractor-failed-with-type\",\"args\":{\"type\":\"java.lang.IllegalStateException\"}}]}",
                ran.stdout().object("failure").toJson());
        assertTrue(ran.stderr().contains("token s3cr3t rejected"), "the whole error is on stderr");
    }

    @Test
    void reportsAFailureInTheExtractorsOwnWordsWithoutTheSdks() throws Exception {
        Ran ran = run(request -> {
            throw Extractor.fail("No pom.xml in the project");
        }, Files.createTempDirectory("projections-java-sdk"));
        assertEqual("{\"summary\":\"No pom.xml in the project\"}", ran.stdout().object("failure").toJson());
    }

    @Test
    void writesAnAuthorsLoneSurrogatesAsReplacementCharacters() throws Exception {
        ByteArrayOutputStream stdout = new ByteArrayOutputStream();
        byte[] request = String.format(REQUEST, Files.createTempDirectory("projections-java-sdk").toString().replace("\\", "\\\\"))
                .getBytes(StandardCharsets.UTF_8);
        Extractor.run(
                given -> {
                    given.warn(Diagnostic.of("slow \ud800").at("a\udc00.txt"));
                    throw Extractor.fail("No \ud83d schema", Diagnostic.of("bad \udfff"));
                },
                new ByteArrayInputStream(request),
                stdout,
                new PrintStream(new ByteArrayOutputStream(), true, StandardCharsets.UTF_8),
                Summaries.SDK);
        String written = stdout.toString(StandardCharsets.UTF_8);
        assertTrue(!written.contains("\\u"), "no lone surrogate is escaped: " + written);
        assertEqual(4, written.split("\uFFFD", -1).length - 1);
    }

    @Test
    void runsToolsWithoutAShellAndBoundsTheirOutput() throws Exception {
        Path root = Files.createTempDirectory("projections-java-sdk");
        Ran ran = run(request -> {
            // One argument with a space and a quote reaches the tool whole, on Windows too.
            ToolOutput output = request.run(ToolFixture.command("print", "a \"b\" c"));
            assertEqual("a \"b\" c", output.stdout());
            assertEqual("warned\n", output.stderr());
            ToolOutputTooLargeException over = assertThrows(
                    ToolOutputTooLargeException.class, () -> request.run(ToolFixture.command("print", "abc").maxStdout(2)));
            assertEqual(Long.valueOf(3), over.written());
            request.run(ToolFixture.command("exit", "3").purpose("Reading\n the  widgets"));
            return new Extraction();
        }, root);
        String summary = ran.stdout().object("failure").string("summary");
        assertTrue(
                summary.startsWith("Reading the widgets failed: ") && summary.endsWith(" exited with exit code 3"),
                summary);
    }

    @Test
    void keepsTheEndOfAToolsStderrFromTheStartOfALine() {
        byte[] tail = ToolRunner.tail(new ByteArrayInputStream("first line\nsecond\nthird".getBytes(StandardCharsets.UTF_8)), 10);
        assertEqual(Limits.OMITTED + "third", new String(tail, StandardCharsets.UTF_8));
    }

    @Test
    void composesPipelinesByStageName() {
        Stage<List<String>> a = new Stage<>("a", names -> names.add("a"));
        Stage<List<String>> b = new Stage<>("b", names -> names.add("b"));
        Pipeline<List<String>> pipeline = new Pipeline<>(a, b)
                .before("a", new Stage<>("first", names -> names.add("first")))
                .replace("b", new Stage<>("c", names -> names.add("c")));
        assertEqual(List.of("first", "a", "c"), pipeline.names());
        IllegalStateException missing = assertThrows(IllegalStateException.class, () -> pipeline.without("b"));
        assertEqual("the pipeline was to run a stage without `b`, which it doesn't have; its stages are first, a, c", missing.getMessage());
        StageFailedException failed = assertThrows(StageFailedException.class, () -> new Pipeline<List<String>>(new Stage<>("x", names -> {
            throw new java.io.IOException("unreadable");
        })).run(new java.util.ArrayList<>()));
        assertEqual("x", failed.stageName());
    }

    @Test
    void statesTheFactsOfADroppedStageUnrecorded() {
        Stage<Object> sealed = new Stage<>("sealed", List.of(List.of("contract", "sealed")), context -> {});
        Stage<Object> printed = new Stage<>("printed", List.of(List.of("contract", "printed")), context -> {});
        List<List<String>> recorded = new Pipeline<>(sealed, printed).without("printed").run(new Object());
        assertEqual(List.of(List.of("contract", "sealed")), recorded);
        Fluency stated = Fluency.state("api/v0", List.of(), recorded);
        assertEqual(java.util.Map.of("api/v0", 3), stated.levels());
        assertTrue(stated.unrecorded().contains(List.of("contract", "printed")), "the dropped stage's fact");
        assertTrue(!stated.unrecorded().contains(List.of("contract", "sealed")), "the recorded fact");
        assertEqual(List.of("contract"), stated.unrecorded().get(0));
        Extraction extraction = stated.stateOn(new Extraction().schema("api/v0"));
        assertEqual(JsonNumber.of(3), extraction.fluency().get("api/v0"));
        assertEqual(stated.unrecorded(), extraction.unrecorded());
        Fluency none = Fluency.state("graph/v0", List.of(), List.of());
        assertTrue(none.levels().isEmpty() && none.unrecorded().isEmpty(), "a schema without facts states nothing");
        Fluency all = Fluency.state("api/v0", List.of(), recordedAll());
        all.stateOn(extraction);
        assertEqual(JsonNumber.of(3), extraction.fluency().get("api/v0"));
        assertTrue(extraction.unrecorded() == null, "stating every fact removes the unrecorded it replaces");
        none.stateOn(extraction);
        assertTrue(extraction.fluency() == null, "stating nothing removes the fluency it replaces");
    }

    /** Every fact of api/v0, as a stage that records them all would. */
    private static List<List<String>> recordedAll() {
        return new java.util.ArrayList<>(Fluency.state("api/v0", List.of(), List.of()).unrecorded());
    }

    @Test
    void refusesARecordedPathThatNamesNoFact() {
        IllegalArgumentException unknown = assertThrows(IllegalArgumentException.class,
                () -> Fluency.state("api/v0", List.of(), List.of(List.of("contract"), List.of("contract", "nonsense"))));
        assertEqual("[\"contract\",\"nonsense\"] names no fact of api/v0 or the vocabularies the extraction follows",
                unknown.getMessage());
    }

    @Test
    void matchesScopeGlobsInLinearTime() {
        String glob = "*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*a*b";
        long start = System.nanoTime();
        assertTrue(!ScopeGlob.withinDeclared(List.of(glob), "a".repeat(200)), "no b, no match");
        assertTrue((System.nanoTime() - start) < 2_000_000_000L, "a glob matches in linear time");
        assertTrue(ScopeGlob.withinDeclared(List.of("src/**/*.{java,kt}"), "src/a/B.kt"), "alternates and recursion");
        assertTrue(ScopeGlob.withinDeclared(List.of("out/*"), "out/app/result.json"), "a folder a glob holds");
    }
}
