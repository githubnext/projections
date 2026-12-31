package com.githubnext.projections.extractors.springroutes;

import com.githubnext.projections.extractor.Contract;
import com.githubnext.projections.extractor.Diagnostic;
import com.githubnext.projections.extractor.Extractor;
import com.githubnext.projections.extractor.Request;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractor.schema.Extraction;
import java.io.IOException;

/** Reads an extraction that was saved, in place of starting the application. */
final class Snapshot {
    private static final String UNREADABLE =
            "The snapshot can't be read: fix the file inputs.snapshot names, or save the extraction again";

    /** What some editors put before a file's text. */
    private static final String BYTE_ORDER_MARK = "\ufeff";

    private Snapshot() {}

    /** The extraction in the revision's file {@code path}, or one without items when the revision has no such file. */
    static Extraction read(Request request, String path) {
        try {
            if (!request.subjectExists(path)) {
                return new Extraction().schema(SpringRoutes.SCHEMA);
            }
            String text = request.readText(path);
            return checked(Json.parse(text.startsWith(BYTE_ORDER_MARK) ? text.substring(1) : text));
        } catch (IOException | IllegalArgumentException unreadable) {
            throw Extractor.fail(UNREADABLE, Diagnostic.of(unreadable.getMessage()).at(path));
        }
    }

    private static Extraction checked(JsonValue value) {
        if (value instanceof JsonObject extraction
                && JsonNumber.of(Contract.PROTOCOL_VERSION).equals(extraction.get("protocolVersion"))
                && JsonString.of(SpringRoutes.SCHEMA).equals(extraction.get("schema"))
                && extraction.get("entities") instanceof JsonArray
                && extraction.get("relationships") instanceof JsonArray) {
            return Extractor.normalize(Extraction.of(extraction));
        }
        throw new IllegalArgumentException("A saved extraction must have protocolVersion " + Contract.PROTOCOL_VERSION
                + ", schema " + SpringRoutes.SCHEMA + ", entities and relationships");
    }
}
