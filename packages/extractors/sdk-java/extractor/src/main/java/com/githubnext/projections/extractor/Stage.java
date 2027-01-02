package com.githubnext.projections.extractor;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * One named step of a composition ({@link Pipeline}): it reads and adds to the context a run shares, such as what a
 * library read and the items it draws. Its name is a stable extension point: an extension puts its own stages before or
 * after it, replaces it or removes it by name.
 *
 * <pre>{@code
 * Stage<Model> read = new Stage<>("acme/read", model -> model.services().addAll(MyReader.read(model.root())));
 * }</pre>
 *
 * @param <C> the context the composition's stages share in one run, which the library names
 */
public final class Stage<C> {
    /**
     * What a stage does over the context; it may throw any exception, which fails the run.
     *
     * @param <C> the context
     */
    @FunctionalInterface
    public interface Step<C> {
        /**
         * Runs the step over {@code context}.
         *
         * @param context the context the run shares
         * @throws Exception the step failed
         */
        void run(C context) throws Exception;
    }

    private final String name;
    private final List<List<String>> facts;
    private final Step<C> step;

    /**
     * A stage named {@code name} that runs {@code step} over the context, and writes no fact.
     *
     * @param name the stage's name, unique in its composition
     * @param step what the stage does; an exception fails the run
     */
    public Stage(String name, Step<C> step) {
        this(name, List.of(), step);
    }

    /**
     * A stage named {@code name} that runs {@code step} over the context and writes {@code facts}
     * (docs/contracts/fluency.md): once it runs, the extraction knows them.
     *
     * @param name the stage's name, unique in its composition
     * @param facts the facts it writes, each its path under {@code data}, such as {@code ["contract", "sealed"]}
     * @param step what the stage does; an exception fails the run
     */
    public Stage(String name, List<? extends List<String>> facts, Step<C> step) {
        if (name == null || name.isEmpty()) {
            throw new IllegalArgumentException("A stage needs a name");
        }
        this.name = name;
        this.facts = copied(Objects.requireNonNull(facts, "facts"));
        this.step = Objects.requireNonNull(step, "step");
    }

    /**
     * The stage's name.
     *
     * @return the name, unique in its composition
     */
    public String name() {
        return name;
    }

    /**
     * The facts the stage writes, which {@link Pipeline#run} records once it runs; a fact no stage that ran records is
     * stated {@code unrecorded} ({@link Fluency}).
     *
     * @return each fact's path under {@code data}, as given
     */
    public List<List<String>> facts() {
        return facts;
    }

    /**
     * Runs the stage over {@code context}, alone: a composition runs its stages in order.
     *
     * @param context the context the run shares
     * @throws Exception the stage failed
     */
    public void run(C context) throws Exception {
        step.run(context);
    }

    @Override
    public String toString() {
        return name;
    }

    /** {@code facts}, each path copied, so no list the caller keeps changes them. */
    private static List<List<String>> copied(List<? extends List<String>> facts) {
        List<List<String>> copy = new ArrayList<>(facts.size());
        for (List<String> fact : facts) {
            copy.add(List.copyOf(Objects.requireNonNull(fact, "a fact")));
        }
        return List.copyOf(copy);
    }
}
