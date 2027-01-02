package com.githubnext.projections.extractor.conformance;

import com.githubnext.projections.extractor.Fluency;
import com.githubnext.projections.extractor.Pipeline;
import com.githubnext.projections.extractor.Stage;
import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonBoolean;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import com.githubnext.projections.extractor.schema.Extraction;
import com.githubnext.projections.extractor.testing.Composition;
import com.githubnext.projections.extractor.testing.Preservation;
import java.util.ArrayList;
import java.util.List;

/** The pipeline tier's families, composition and preservation, and the fluency tier's. */
final class PipelineFamilies {
    private PipelineFamilies() {}

    /**
     * A composition case: its stages, each recording its name in the run's context (one named {@code fails} fails),
     * composed by its operations; the stages' names, or with {@code run}, the names the run recorded.
     */
    static JsonValue composition(JsonObject testCase) {
        List<Stage<List<String>>> stages = new ArrayList<>();
        strings(testCase.array("stages")).forEach(name -> stages.add(recording(name)));
        Pipeline<List<String>> pipeline = new Pipeline<>(stages);
        JsonArray operations = testCase.array("operations");
        for (JsonValue operation : operations == null ? new JsonArray() : operations) {
            pipeline = operate(pipeline, (JsonArray) operation);
        }
        if (!JsonBoolean.TRUE.equals(testCase.get("run"))) {
            return JsonArray.ofStrings(pipeline.names());
        }
        List<String> ran = new ArrayList<>();
        pipeline.run(ran);
        return JsonArray.ofStrings(ran);
    }

    private static Pipeline<List<String>> operate(Pipeline<List<String>> pipeline, JsonArray operation) {
        String name = ((JsonString) operation.get(1)).value();
        String kind = ((JsonString) operation.get(0)).value();
        switch (kind) {
            case "before":
                return pipeline.before(name, recording((JsonArray) operation.get(2)));
            case "after":
                return pipeline.after(name, recording((JsonArray) operation.get(2)));
            case "replace":
                return pipeline.replace(name, recording(((JsonString) operation.get(2)).value()));
            case "without":
                return pipeline.without(name);
            default:
                throw new IllegalStateException("No composition operation " + kind);
        }
    }

    @SuppressWarnings("unchecked")
    private static Stage<List<String>>[] recording(JsonArray names) {
        return strings(names).stream().map(PipelineFamilies::recording).toArray(Stage[]::new);
    }

    private static Stage<List<String>> recording(String name) {
        return new Stage<>(name, ran -> {
            if (name.equals("fails")) {
                throw new IllegalStateException("the stage `fails` ran");
            }
            ran.add(name);
        });
    }

    private static List<String> strings(JsonArray names) {
        List<String> strings = new ArrayList<>();
        for (JsonValue name : names == null ? new JsonArray() : names) {
            strings.add(((JsonString) name).value());
        }
        return strings;
    }

    /**
     * A fluency case: its stages, each recording its facts, composed by its operations as a composition case's are (each
     * stage an object) and run; what the extraction states of its fluency, each field left out when it states none.
     */
    static JsonValue fluency(JsonObject testCase) {
        List<Stage<Object>> stages = new ArrayList<>();
        testCase.array("stages").forEach(stage -> stages.add(factual((JsonObject) stage)));
        Pipeline<Object> pipeline = new Pipeline<>(stages);
        JsonArray operations = testCase.array("operations");
        for (JsonValue each : operations == null ? new JsonArray() : operations) {
            JsonArray operation = (JsonArray) each;
            String name = ((JsonString) operation.get(1)).value();
            String kind = ((JsonString) operation.get(0)).value();
            pipeline = switch (kind) {
                case "before" -> pipeline.before(name, factual((JsonArray) operation.get(2)));
                case "after" -> pipeline.after(name, factual((JsonArray) operation.get(2)));
                case "replace" -> pipeline.replace(name, factual((JsonObject) operation.get(2)));
                case "without" -> pipeline.without(name);
                default -> throw new IllegalStateException("No composition operation " + kind);
            };
        }
        List<List<String>> recorded = pipeline.run(new Object());
        Fluency stated = Fluency.state(testCase.string("schema"), strings(testCase.array("vocabularies")), recorded);
        JsonObject answer = new JsonObject();
        if (!stated.levels().isEmpty()) {
            JsonObject levels = new JsonObject();
            stated.levels().forEach((owner, level) -> levels.put(owner, JsonNumber.of(level)));
            answer.put("fluency", levels);
        }
        if (!stated.unrecorded().isEmpty()) {
            JsonArray unrecorded = new JsonArray();
            stated.unrecorded().forEach(path -> unrecorded.add(JsonArray.ofStrings(path)));
            answer.put("unrecorded", unrecorded);
        }
        return answer;
    }

    @SuppressWarnings("unchecked")
    private static Stage<Object>[] factual(JsonArray stages) {
        List<Stage<Object>> factual = new ArrayList<>();
        stages.forEach(stage -> factual.add(factual((JsonObject) stage)));
        return factual.toArray(Stage[]::new);
    }

    /** A stage that does nothing and writes the facts {@code stage} lists. */
    private static Stage<Object> factual(JsonObject stage) {
        List<List<String>> facts = new ArrayList<>();
        JsonArray listed = stage.array("facts");
        for (JsonValue fact : listed == null ? new JsonArray() : listed) {
            facts.add(strings((JsonArray) fact));
        }
        return new Stage<>(stage.string("name"), facts, context -> {});
    }

    /**
     * A preservation case: the harness over the built-in's extraction and the extension's ({@code again} the second
     * time, when the case has it), each read afresh; the IDs the extension adds.
     */
    static JsonValue preservation(JsonObject testCase) {
        int[] runs = {0};
        Composition composition = Preservation.compose(
                () -> read(testCase.get("builtIn")),
                () -> read(++runs[0] > 1 && testCase.containsKey("again") ? testCase.get("again") : testCase.get("extended")));
        return new JsonObject().with("added", JsonArray.ofStrings(composition.added()));
    }

    /** A well-formed case: the harness over one extraction, as the built-in's and the extension's alike. */
    static JsonValue wellFormed(JsonObject testCase) {
        Preservation.compose(() -> read(testCase.get("extraction")), () -> read(testCase.get("extraction")));
        return new JsonObject().with("wellFormed", JsonBoolean.TRUE);
    }

    private static Extraction read(JsonValue extraction) {
        return Extraction.of((JsonObject) Json.deepCopy(extraction));
    }
}
