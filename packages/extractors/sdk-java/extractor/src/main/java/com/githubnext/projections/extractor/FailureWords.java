package com.githubnext.projections.extractor;

import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import java.util.List;
import java.util.Map;

/**
 * A failure's summary as messages of the extractor SDKs' English catalog
 * (.decisions/0119-producer-words-are-a-catalog-beside-it.md): each an ID of packages/extractors/sdk/messages/en.json and
 * its arguments, which every SDK emits alike for the same failure, beside the summary's English, which this SDK writes
 * as it always has: it formats no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md).
 *
 * <p>A message is {@code {"id": ..., "args": {...}}}, each argument text or a whole number (an exit code, a byte count),
 * never text a number is written in.
 */
final class FailureWords {
    /** An extractor that ended with an error the SDK has no other words for, and with its type ({@code type}). */
    static final String EXTRACTOR_FAILED = "sdk.extractor-failed";

    static final String EXTRACTOR_FAILED_WITH_TYPE = "sdk.extractor-failed-with-type";

    /** What the extractor was doing when a tool {@link Request#run} ran failed, in its author's words. */
    static final String PURPOSE_FAILED = "sdk.purpose-failed";

    /** A stage of a pipeline that failed ({@code stage}, quoted as the summary quotes it), and with the error's type. */
    static final String STAGE_FAILED = "sdk.composition-stage-failed";

    static final String STAGE_FAILED_WITH_TYPE = "sdk.composition-stage-failed-with-type";

    /** A tool that didn't start, exited with an exit code other than 0, or failed otherwise (its stdout isn't UTF-8). */
    static final String TOOL_NOT_STARTED = "sdk.tool-not-started";

    static final String TOOL_EXITED = "sdk.tool-exited";

    static final String TOOL_FAILED = "sdk.tool-failed";

    /** A tool that wrote more to stdout than it was allowed: {@code over} says which limit, {@code setting} what raises it. */
    static final String TOOL_OUTPUT_TOO_LARGE = "sdk.tool-output-too-large";

    /** The setting of a command that bounds its stdout below the extraction's limit, as this SDK names it. */
    private static final String OUTPUT_SETTING = "maxStdout";

    /** Each message whose summary also says the error's type, by the message without it. */
    private static final Map<String, String> WITH_TYPE = Map.of(
            EXTRACTOR_FAILED, EXTRACTOR_FAILED_WITH_TYPE,
            STAGE_FAILED, STAGE_FAILED_WITH_TYPE);

    private FailureWords() {}

    /** One message of a failure's words: its ID in the SDKs' catalog, and its arguments, each text or a whole number. */
    record Message(String id, JsonObject args) {
        /** The message {@code id}, without arguments until {@link #with} gives them. */
        Message(String id) {
            this(id, new JsonObject());
        }

        /** This message, its argument {@code name} the text {@code value}. */
        Message with(String name, String value) {
            args.put(name, JsonString.of(value));
            return this;
        }

        /** This message, its argument {@code name} the whole number {@code value}. */
        Message with(String name, long value) {
            args.put(name, JsonNumber.of(value));
            return this;
        }
    }

    /** That the stage {@code stage} failed, its name quoted as the summary quotes it. */
    static Message stage(String stage) {
        return new Message(STAGE_FAILED).with("stage", "`" + stage + "`");
    }

    /** That the extractor was doing {@code purpose} when a tool failed. */
    static Message purpose(String purpose) {
        return new Message(PURPOSE_FAILED).with("purpose", purpose);
    }

    /** {@code said}, which ends a summary, also saying the error's type when there is one; null when it can't. */
    static Message withType(Message said, String type) {
        if (type == null) {
            return said;
        } else if (WITH_TYPE.containsKey(said.id())) {
            return new Message(WITH_TYPE.get(said.id()), new JsonObject(said.args())).with("type", type);
        } else {
            return null;
        }
    }

    /** What a failure's summary says of {@code failed}, as the SDKs' message: null for one without its tool's name. */
    static Message ofTool(ToolException failed) {
        String tool = failed.tool();
        if (tool == null || tool.isEmpty()) {
            return null;
        } else if (failed instanceof ToolFailedException exited) {
            return new Message(TOOL_EXITED).with("tool", tool).with("code", exited.exitCode());
        } else if (failed instanceof ToolOutputTooLargeException over) {
            return tooLarge(tool, over);
        } else if (failed instanceof ToolNotStartedException) {
            return new Message(TOOL_NOT_STARTED).with("tool", tool);
        } else {
            return new Message(TOOL_FAILED).with("tool", tool);
        }
    }

    /**
     * {@code parts} as a failure's words for a summary whose whole text is {@code text}, each text argument as a summary
     * says it ({@link SummaryText#summarized}): null for no parts, more than {@link Limits#MAX_WORDS}, a part that has
     * none (a summary partly in other words has none), or a summary its bound cuts, which they'd say more than.
     */
    static JsonArray of(List<Message> parts, String text) {
        boolean worded = parts != null && !parts.isEmpty() && parts.size() <= Limits.MAX_WORDS && !parts.contains(null);
        if (!worded || !SummaryText.fits(text)) {
            return null;
        }
        JsonArray words = new JsonArray();
        for (Message part : parts) {
            JsonObject args = new JsonObject();
            part.args().forEach((name, arg) -> args.put(name, arg instanceof JsonString string
                    ? JsonString.of(SummaryText.summarized(string.value()))
                    : arg));
            words.add(new JsonObject().with("id", part.id()).with("args", args));
        }
        return words;
    }

    /** What a tool that wrote too much says: which limit it wrote past ({@code over}), and which setting raises it. */
    private static Message tooLarge(String tool, ToolOutputTooLargeException over) {
        Long written = over.written();
        Integer extraction = over.extractionLimit();
        Message said = new Message(TOOL_OUTPUT_TOO_LARGE)
                .with("tool", tool)
                .with("setting", OUTPUT_SETTING)
                .with("most", Contract.MAX_STDOUT);
        if (written == null) {
            return said.with("over", "most");
        }
        said.with("written", written).with("limit", over.limit());
        if (extraction == null) {
            return said.with("over", "extraction");
        } else {
            String which = written <= extraction ? "command" : "command-and-extraction";
            return said.with("over", which).with("extraction", extraction);
        }
    }
}
