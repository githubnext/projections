package com.githubnext.projections.extractor;

import com.githubnext.projections.extractor.json.Json;
import com.githubnext.projections.extractor.json.JsonArray;
import com.githubnext.projections.extractor.json.JsonNumber;
import com.githubnext.projections.extractor.json.JsonObject;
import com.githubnext.projections.extractor.schema.Extraction;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;

/**
 * What an extraction states of its fluency (docs/contracts/fluency.md): the level it writes for each schema and
 * vocabulary it follows that has facts, and the facts of those levels its stages didn't record, from the fact table
 * every SDK shares.
 *
 * <pre>{@code
 * List<List<String>> recorded = pipeline.run(model);
 * Fluency.state("api/v0", List.of(), recorded).stateOn(model.extraction());
 * }</pre>
 */
public final class Fluency {
    private final Map<String, Integer> levels;
    private final List<List<String>> unrecorded;

    private Fluency(Map<String, Integer> levels, List<List<String>> unrecorded) {
        this.levels = levels;
        this.unrecorded = unrecorded;
    }

    /**
     * What an extraction of {@code schema}, following {@code vocabularies}, states when its stages recorded the facts
     * at {@code recorded} (what {@link Pipeline#run} returns): the current level of the schema and each vocabulary with
     * facts, and every fact of them not recorded. Nothing when none has facts.
     *
     * @param schema the extraction's schema, such as {@code api/v0}
     * @param vocabularies the vocabularies it follows
     * @param recorded the facts the stages that ran record, each its path under {@code data}
     * @return what the extraction states
     * @throws IllegalArgumentException a recorded path names no fact of the schema or the vocabularies, which a typo
     *     would
     */
    public static Fluency state(String schema, List<String> vocabularies, List<? extends List<String>> recorded) {
        Objects.requireNonNull(schema, "schema");
        List<String> owners = new ArrayList<>();
        owners.add(schema);
        owners.addAll(Objects.requireNonNull(vocabularies, "vocabularies"));
        List<Contract.Fact> known = Contract.FACTS.stream().filter(fact -> owners.contains(fact.owner())).toList();
        for (List<String> path : Objects.requireNonNull(recorded, "recorded")) {
            if (known.stream().noneMatch(fact -> fact.path().equals(path))) {
                throw new IllegalArgumentException(Words.say(
                        Messages.FACT_UNKNOWN, "fact", Json.write(JsonArray.ofStrings(path)), "schema", schema));
            }
        }
        Map<String, Integer> levels = new LinkedHashMap<>();
        for (Contract.Fact fact : known) {
            levels.merge(fact.owner(), fact.since(), Math::max);
        }
        if (levels.isEmpty()) {
            return new Fluency(Map.of(), List.of());
        }
        List<List<String>> unrecorded = known.stream()
                .map(Contract.Fact::path)
                .filter(path -> !recorded.contains(path))
                .sorted(Fluency::byPath)
                .distinct()
                .toList();
        return new Fluency(Collections.unmodifiableMap(levels), unrecorded);
    }

    /**
     * The level the extraction writes for each schema and vocabulary it follows that has facts: its {@code fluency}.
     *
     * @return each owner's level, empty when none has facts
     */
    public Map<String, Integer> levels() {
        return levels;
    }

    /**
     * The facts of those levels that no stage recorded, in order of path, key by key: its {@code unrecorded}.
     *
     * @return each fact's path, empty when every fact was recorded
     */
    public List<List<String>> unrecorded() {
        return unrecorded;
    }

    /**
     * Writes what the extraction states to {@code extraction}: its {@code fluency} when a level is stated, and its
     * {@code unrecorded} when a fact is; each other field as it was.
     *
     * @param extraction the extraction
     * @return {@code extraction}
     */
    public Extraction stateOn(Extraction extraction) {
        Objects.requireNonNull(extraction, "extraction");
        if (!levels.isEmpty()) {
            JsonObject fluency = new JsonObject();
            levels.forEach((owner, level) -> fluency.put(owner, JsonNumber.of(level)));
            extraction.fluency(fluency);
        }
        if (!unrecorded.isEmpty()) {
            extraction.unrecorded(unrecorded);
        }
        return extraction;
    }

    /** Orders paths key by key, by UTF-16 code units, as the Engine does: a path before the longer ones it starts. */
    private static int byPath(List<String> a, List<String> b) {
        for (int index = 0; index < Math.min(a.size(), b.size()); index++) {
            int order = a.get(index).compareTo(b.get(index));
            if (order != 0) {
                return order;
            }
        }
        return Integer.compare(a.size(), b.size());
    }
}
