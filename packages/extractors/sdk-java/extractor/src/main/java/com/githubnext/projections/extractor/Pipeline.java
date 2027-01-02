package com.githubnext.projections.extractor;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.Iterator;
import java.util.List;
import java.util.Objects;
import java.util.Set;

/**
 * An ordered, immutable composition of named stages: a library's defaults, or an extension of them. Each operation
 * ({@link #before}, {@link #after}, {@link #replace}, {@link #without}) returns a new composition and leaves this one
 * as it is. A composition is checked as it is composed: an operation that names a stage the composition doesn't have,
 * or that leaves it two stages with one name, throws an {@link IllegalStateException} saying so, so no stage runs in a
 * composition that isn't what its author meant. Its stages may need and give {@link Guarantee}s (decision 0231): a
 * replacement that drops one the stage it replaces gave throws as it is composed, and {@link #check}, which a run calls
 * before any stage runs, throws when a stage needs one no stage before it gives.
 *
 * <pre>{@code
 * Pipeline<Model> pipeline = Library.defaults().after("acme/read", new Stage<>("team/owners", Owners::add));
 * pipeline.run(model);
 * }</pre>
 *
 * @param <C> the context the stages share in one run, which the library names: a type of its own, holding what it
 *     read and what it draws
 */
public final class Pipeline<C> implements Iterable<Stage<C>> {
    private static final String SEPARATOR = ", ";

    private final List<Stage<C>> stages;

    /**
     * A composition of {@code stages}, in the order they run.
     *
     * @param stages the stages, each with a name none of the others has
     * @throws IllegalStateException two of the stages have one name
     */
    @SafeVarargs
    @SuppressWarnings("varargs") // Only read, into a list of its own.
    public Pipeline(Stage<C>... stages) {
        this(copied(stages));
    }

    /**
     * A composition of {@code stages}, in the order they run.
     *
     * @param stages the stages, each with a name none of the others has
     * @throws IllegalStateException two of the stages have one name
     */
    public Pipeline(List<Stage<C>> stages) {
        this.stages = List.copyOf(stages);
        unique(this.stages);
    }

    /**
     * The stages, in the order they run.
     *
     * @return the stages
     */
    public List<Stage<C>> stages() {
        return stages;
    }

    /**
     * The stages' names, in the order they run.
     *
     * @return the names
     */
    public List<String> names() {
        return stages.stream().map(Stage::name).toList();
    }

    /**
     * This composition with {@code added} put before the stage named {@code name}.
     *
     * @param name the stage to run them before
     * @param added the stages to add, in the order they run
     * @return the new composition
     * @throws IllegalStateException the composition has no stage named {@code name}, or would have two stages with one
     *     name
     */
    @SafeVarargs
    @SuppressWarnings("varargs") // Only read, into a list of its own.
    public final Pipeline<C> before(String name, Stage<C>... added) {
        int at = indexOf(name, "before");
        List<Stage<C>> composed = new ArrayList<>(stages);
        composed.addAll(at, copied(added));
        return new Pipeline<>(composed);
    }

    /**
     * This composition with {@code added} put after the stage named {@code name}.
     *
     * @param name the stage to run them after
     * @param added the stages to add, in the order they run
     * @return the new composition
     * @throws IllegalStateException the composition has no stage named {@code name}, or would have two stages with one
     *     name
     */
    @SafeVarargs
    @SuppressWarnings("varargs") // Only read, into a list of its own.
    public final Pipeline<C> after(String name, Stage<C>... added) {
        int at = indexOf(name, "after");
        List<Stage<C>> composed = new ArrayList<>(stages);
        composed.addAll(at + 1, copied(added));
        return new Pipeline<>(composed);
    }

    /**
     * This composition with {@code stage} in place of the stage named {@code name}. A guarantee {@code stage} gives
     * without a check keeps every check the replaced stage declared of it, each of which must hold.
     *
     * @param name the stage to replace
     * @param stage the stage to run instead, which gives each guarantee the replaced stage gave
     * @return the new composition
     * @throws IllegalStateException the composition has no stage named {@code name}, would have two stages with one
     *     name, or {@code stage} doesn't give a guarantee the stage it replaces gave
     */
    public Pipeline<C> replace(String name, Stage<C> stage) {
        int at = indexOf(name, "in place of");
        List<Stage<C>> composed = new ArrayList<>(stages);
        composed.set(at, Objects.requireNonNull(stage, "stage"));
        // A name the replacement repeats is the composition's failure before any guarantee it drops.
        unique(composed);
        composed.set(at, stage.keeping(stages.get(at)));
        return new Pipeline<>(composed);
    }

    /**
     * This composition without the stage named {@code name}.
     *
     * @param name the stage to remove
     * @return the new composition
     * @throws IllegalStateException the composition has no stage named {@code name}
     */
    public Pipeline<C> without(String name) {
        int at = indexOf(name, "without");
        List<Stage<C>> composed = new ArrayList<>(stages);
        composed.remove(at);
        return new Pipeline<>(composed);
    }

    /**
     * Throws, with the SDK contract's words, when a stage needs a guarantee no stage before it gives: the first such
     * need, in the order the stages run, naming the first stage after it that gives it, if one does. A run checks it
     * before any stage runs.
     *
     * @throws IllegalStateException a stage needs a guarantee no stage before it gives
     */
    public void check() {
        for (int at = 0; at < stages.size(); at++) {
            Stage<C> stage = stages.get(at);
            for (String need : stage.needed()) {
                if (stages.subList(0, at).stream().noneMatch(earlier -> earlier.givesValue(need))) {
                    Stage<C> giver = stages.subList(at + 1, stages.size()).stream()
                            .filter(later -> later.givesValue(need))
                            .findFirst()
                            .orElse(null);
                    throw new IllegalStateException(unmet(stage, need, giver));
                }
            }
        }
    }

    /**
     * Checks the composition ({@link #check}), then runs each stage over {@code context}, in order, and stops at the
     * first that fails. Once a stage has run, the check of each guarantee it gives that carries one runs
     * ({@link Stage#gave}).
     *
     * @param context the context the stages share
     * @throws IllegalStateException a stage needs a guarantee no stage before it gives, or a guarantee a stage gives
     *     doesn't hold once it has run
     * @throws StageFailedException a stage failed; its exception is the cause
     */
    public void run(C context) {
        check();
        for (Stage<C> stage : stages) {
            try {
                stage.run(context);
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
                throw new StageFailedException(stage.name(), interrupted);
            } catch (Exception failure) {
                throw new StageFailedException(stage.name(), failure);
            }
            stage.gave(context);
        }
    }

    @Override
    public Iterator<Stage<C>> iterator() {
        return stages.iterator();
    }

    /** The stages' names, in order. */
    @Override
    public String toString() {
        return String.join(SEPARATOR, names());
    }

    /** {@code stages} as a list, each read from the array rather than the array itself kept. */
    private static <C> List<Stage<C>> copied(Stage<C>[] stages) {
        List<Stage<C>> copy = new ArrayList<>(stages.length);
        for (Stage<C> stage : stages) {
            copy.add(Objects.requireNonNull(stage, "stage"));
        }
        return copy;
    }

    /** Throws, with the SDK contract's words, when two of {@code stages} have one name: the first a later one repeats. */
    private static <C> void unique(List<Stage<C>> stages) {
        Set<String> seen = new HashSet<>();
        for (Stage<C> stage : stages) {
            if (!seen.add(stage.name())) {
                String names = String.join(SEPARATOR, stages.stream().map(Stage::name).toList());
                throw new IllegalStateException(Words.say(Messages.STAGE_DUPLICATE, "name", stage.name(), "stages", names));
            }
        }
    }

    /**
     * The SDK contract's words for {@code stage}'s {@code need}, which no stage before it gives, and {@code giver}, the
     * first after it that does, or null when none does.
     */
    private static <C> String unmet(Stage<C> stage, String need, Stage<C> giver) {
        if (giver == null) {
            return Words.say(Messages.GUARANTEE_NOT_GIVEN, "stage", stage.name(), "guarantee", need);
        }
        return Words.say(Messages.GUARANTEE_GIVEN_LATER, "stage", stage.name(), "guarantee", need, "giver", giver.name());
    }

    private int indexOf(String name, String place) {
        Objects.requireNonNull(name, "name");
        for (int at = 0; at < stages.size(); at++) {
            if (stages.get(at).name().equals(name)) {
                return at;
            }
        }
        throw new IllegalStateException(Words.say(
                Messages.STAGE_MISSING, "place", place, "name", name, "stages", String.join(SEPARATOR, names())));
    }
}
