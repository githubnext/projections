package com.githubnext.projections.extractor;

import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonValue;
import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.List;

/** What an extractor writes on stdout: its extraction's JSON, or a failure report, with the warnings beside it. */
final class Output {
    private Output() {}

    /** The failure report for {@code failure} and {@code warnings}. */
    static JsonObject report(ExtractorFailedException failure, List<Diagnostic> warnings) {
        JsonObject reported = new JsonObject().with("summary", failure.summary());
        if (failure.first() != null) {
            reported.put("first", failure.first().toJson());
        }
        JsonObject report = new JsonObject()
                .with("protocolVersion", JsonNumber.of(Contract.PROTOCOL_VERSION))
                .with("failure", reported);
        if (!warnings.isEmpty()) {
            report.put("warnings", diagnostics(warnings));
        }
        return report;
    }

    static JsonArray diagnostics(List<Diagnostic> diagnostics) {
        JsonArray array = new JsonArray();
        diagnostics.forEach(diagnostic -> array.add(diagnostic.toJson()));
        return array;
    }

    static void writeJson(JsonValue document, OutputStream output) {
        try {
            output.write(Json.write(document).getBytes(StandardCharsets.UTF_8));
            output.flush();
        } catch (IOException unwritable) {
            throw new UncheckedIOException(unwritable);
        }
    }
}
