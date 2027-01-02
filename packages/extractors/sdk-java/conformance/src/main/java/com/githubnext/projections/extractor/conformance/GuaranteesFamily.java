package com.githubnext.projections.extractor.conformance;

import com.githubnext.projections.extractor.Guarantee;
import com.githubnext.projections.extractor.Pipeline;
import com.githubnext.projections.extractor.Stage;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonBoolean;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.json.JsonString;
import com.githubnext.projections.extractor.json.JsonValue;
import java.util.ArrayList;
import java.util.List;

/**
 * The guarantees family (decision 0231): a guarantee's value, or a pipeline whose stages, each a name or
 * {@code {name, gives, needs, checks}}, record their names as a composition case's do (one named {@code fails} fails),
 * composed by its operations; the stages' names once the pipeline is checked, or with {@code run}, the names the run
 * recorded. A guarantee a stage {@code checks} holds once the stage it names has run.
 */
final class GuaranteesFamily {
    private static final String SEPARATOR = "/guarantee/";

    private GuaranteesFamily() {}

    /** A guarantees case's answer: the guarantee's value, or the stages' names, checked or as they ran. */
    static JsonValue answer(JsonObject testCase) {
        JsonArray parts = testCase.array("guarantee");
        if (parts != null) {
            String extractor = ((JsonString) parts.get(0)).value();
            String name = ((JsonString) parts.get(1)).value();
            return JsonString.of(new Guarantee<List<String>>(extractor, name).value());
        }
        Pipeline<List<String>> pipeline = new Pipeline<>(stages(testCase.array("stages")));
        JsonArray operations = testCase.array("operations");
        for (JsonValue operation : operations == null ? new JsonArray() : operations) {
            pipeline = operate(pipeline, (JsonArray) operation);
        }
        if (!JsonBoolean.TRUE.equals(testCase.get("run"))) {
            pipeline.check();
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
                return pipeline.before(name, array(stages((JsonArray) operation.get(2))));
            case "after":
                return pipeline.after(name, array(stages((JsonArray) operation.get(2))));
            case "replace":
                return pipeline.replace(name, recording(operation.get(2)));
            case "without":
                return pipeline.without(name);
            default:
                throw new IllegalStateException("No composition operation " + kind);
        }
    }

    private static List<Stage<List<String>>> stages(JsonArray specs) {
        List<Stage<List<String>>> stages = new ArrayList<>();
        for (JsonValue spec : specs == null ? new JsonArray() : specs) {
            stages.add(recording(spec));
        }
        return stages;
    }

    @SuppressWarnings("unchecked")
    private static Stage<List<String>>[] array(List<Stage<List<String>>> stages) {
        return stages.toArray(Stage[]::new);
    }

    /** The stage {@code spec} declares: a name, or {@code {name, gives, needs, checks}}. */
    private static Stage<List<String>> recording(JsonValue spec) {
        if (spec instanceof JsonString name) {
            return recording(name.value());
        }
        JsonObject declared = (JsonObject) spec;
        JsonObject checks = declared.object("checks");
        Stage<List<String>> stage = recording(declared.string("name"));
        for (String given : strings(declared.array("gives"))) {
            String ran = checks == null ? null : checks.string(given);
            stage = stage.gives(guarantee(given, ran));
        }
        for (String needed : strings(declared.array("needs"))) {
            stage = stage.needs(guarantee(needed, null));
        }
        return stage;
    }

    private static Stage<List<String>> recording(String name) {
        return new Stage<>(name, ran -> {
            if (name.equals("fails")) {
                throw new IllegalStateException("the stage `fails` ran");
            }
            ran.add(name);
        });
    }

    /** The guarantee whose value is {@code value}, which holds once {@code ran} has run, when it names a stage. */
    private static Guarantee<List<String>> guarantee(String value, String ran) {
        int at = value.indexOf(SEPARATOR);
        if (at < 0) {
            throw new IllegalStateException(value + " isn't a guarantee's value");
        }
        Guarantee<List<String>> guarantee =
                new Guarantee<>(value.substring(0, at), value.substring(at + SEPARATOR.length()));
        if (ran == null) {
            return guarantee;
        }
        return guarantee.checked(names -> names.contains(ran));
    }

    private static List<String> strings(JsonArray values) {
        List<String> strings = new ArrayList<>();
        for (JsonValue value : values == null ? new JsonArray() : values) {
            strings.add(((JsonString) value).value());
        }
        return strings;
    }
}
