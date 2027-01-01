package com.githubnext.projections.extractor.conformance;

import com.githubnext.projections.extractor.Contract;
import com.githubnext.projections.extractor.Extractor;
import com.githubnext.projections.extractor.Launch;
import com.githubnext.projections.extractor.Summaries;
import com.githubnext.projections.extractor.ToolCommand;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonBoolean;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractor.schema.Extraction;
import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * A started case: an extractor run as a process of its own, as {@link Extractor#run(Extractor.Extract)} runs one, with
 * the runner's {@link Launch#REPORT_STARTED} when the case reports, that runs each of the case's tools with the SDK's
 * tool runner and then writes an extraction with no items; the first tool that fails fails it. Its answer is its exit
 * status and the document it wrote.
 */
final class StartedFamily {
    /** The environment variable that hands the case to the extractor this driver runs as. */
    private static final String CASE = "PROJECTIONS_CONFORMANCE_CASE";

    /** The argument that runs this driver as the case's extractor. */
    static final String ARGUMENT = "--started";

    private StartedFamily() {}

    static JsonValue answer(JsonObject testCase) {
        String java = ProcessHandle.current().info().command().orElse("java");
        ProcessBuilder builder = new ProcessBuilder(
                java, "-cp", System.getProperty("java.class.path"), Driver.class.getName(), ARGUMENT);
        builder.environment().put(CASE, testCase.toJson());
        builder.environment().remove(Launch.REPORT_STARTED);
        if (testCase.get("report") instanceof JsonBoolean report && report.value()) {
            builder.environment().put(Launch.REPORT_STARTED, "1");
        }
        builder.redirectError(ProcessBuilder.Redirect.INHERIT);
        try {
            Process process = builder.start();
            try (OutputStream stdin = process.getOutputStream()) {
                stdin.write(testCase.get("stdin").toJson().getBytes(StandardCharsets.UTF_8));
            }
            byte[] stdout = process.getInputStream().readAllBytes();
            int exit = process.waitFor();
            return new JsonObject().with("exit", JsonNumber.of(exit)).with("document", Json.parse(stdout));
        } catch (IOException unstarted) {
            throw new UncheckedIOException(unstarted);
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException(interrupted);
        }
    }

    /**
     * The case's extractor, run as this process: it runs each tool in the project's directory, with no trust check,
     * given its purpose when it has one, then writes an extraction with no items, and exits with its status.
     */
    static void starting() {
        JsonObject testCase = (JsonObject) Json.parse(System.getenv(CASE).getBytes(StandardCharsets.UTF_8));
        Extractor.run(
                request -> {
                    for (JsonValue each : testCase.array("tools")) {
                        JsonObject tool = (JsonObject) each;
                        List<String> command = new ArrayList<>();
                        tool.array("command").forEach(word -> command.add(((JsonString) word).value()));
                        request.run(
                                new ToolCommand(command.get(0), command.subList(1, command.size()))
                                        .purpose(tool.string("purpose")),
                                false);
                    }
                    return Extraction.of(new JsonObject()
                            .with("protocolVersion", JsonNumber.of(Contract.PROTOCOL_VERSION))
                            .with("schema", Contract.DEFAULT_SCHEMA)
                            .with("entities", new JsonArray())
                            .with("relationships", new JsonArray()));
                },
                Summaries.SDK);
    }
}
