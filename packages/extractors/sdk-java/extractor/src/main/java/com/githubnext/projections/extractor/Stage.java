package com.githubnext.projections.extractor;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;

/**
 * One named step of a composition ({@link Pipeline}): it reads and adds to the context a run shares, such as what a
 * library read and the items it draws. Its name is a stable extension point: an extension puts its own stages before or
 * after it, replaces it or removes it by name. It may say what it promises the stages after it ({@link #gives}) and
 * what it requires of those before it ({@link #needs}), as {@link Guarantee}s the composition enforces (decision 0231).
 * It is immutable: each of those returns a new stage.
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
    private final Step<C> step;
    /** The guarantees it gives the stages after it. */
    private final List<Guarantee<C>> promised;
    /** The values of the guarantees it needs a stage before it to give. */
    private final List<String> required;

    /**
     * A stage named {@code name} that runs {@code step} over the context.
     *
     * @param name the stage's name, unique in its composition
     * @param step what the stage does; an exception fails the run
     */
    public Stage(String name, Step<C> step) {
        this(name, step, List.of(), List.of());
    }

    private Stage(String name, Step<C> step, List<Guarantee<C>> promised, List<String> required) {
        if (name == null || name.isEmpty()) {
            throw new IllegalArgumentException("A stage needs a name");
        }
        this.name = name;
        this.step = Objects.requireNonNull(step, "step");
        this.promised = List.copyOf(promised);
        this.required = List.copyOf(required);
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
     * This stage, giving {@code guarantees} to the stages after it: once it has run in a composition, the check of each
     * that carries one runs, and the run fails when it finds the promise doesn't hold.
     *
     * @param guarantees what it promises the stages after it
     * @return the stage, giving them as well as what it gave
     */
    @SafeVarargs
    @SuppressWarnings("varargs") // Only read, into a list of its own.
    public final Stage<C> gives(Guarantee<C>... guarantees) {
        List<Guarantee<C>> added = new ArrayList<>(promised);
        for (Guarantee<C> guarantee : guarantees) {
            added.add(Objects.requireNonNull(guarantee, "guarantee"));
        }
        return new Stage<>(name, step, added, required);
    }

    /**
     * This stage, needing a stage before it to give {@code guarantees}: a composition in which none does fails before
     * any stage runs.
     *
     * @param guarantees what it requires of the stages before it
     * @return the stage, needing them as well as what it needed
     */
    @SafeVarargs
    @SuppressWarnings("varargs") // Only read, into a list of its own.
    public final Stage<C> needs(Guarantee<C>... guarantees) {
        List<String> added = new ArrayList<>(required);
        for (Guarantee<C> guarantee : guarantees) {
            added.add(Objects.requireNonNull(guarantee, "guarantee").value());
        }
        return new Stage<>(name, step, promised, added);
    }

    /**
     * The values of the guarantees it gives, in the order it declares them.
     *
     * @return the values
     */
    public List<String> given() {
        return promised.stream().map(Guarantee::value).toList();
    }

    /**
     * The values of the guarantees it needs, in the order it declares them.
     *
     * @return the values
     */
    public List<String> needed() {
        return required;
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

    /**
     * What a composition does once this stage has run over {@code context}: runs the check of each guarantee it gives
     * that carries one. {@link Pipeline#run} calls it after each stage; a library that runs its stages itself calls it
     * after each, once its {@link #run} has returned.
     *
     * @param context the context the stage ran over
     * @throws IllegalStateException a guarantee it gives doesn't hold; the message is the SDK contract's, naming the
     *     stage and the guarantee
     */
    public void gave(C context) {
        for (Guarantee<C> given : promised) {
            if (!given.holds(context)) {
                throw new IllegalStateException(
                        Words.say(Messages.GUARANTEE_BROKEN, "stage", name, "guarantee", given.value()));
            }
        }
    }

    /** Whether it gives the guarantee whose value is {@code value}. */
    boolean givesValue(String value) {
        return promised.stream().anyMatch(given -> given.value().equals(value));
    }

    /**
     * This stage, in place of {@code replaced}: each guarantee it gives without a check keeps every check
     * {@code replaced} declares of it, all of which must hold, so a wrapper that skips the stage it wraps is still found
     * out.
     *
     * @throws IllegalStateException it doesn't give a guarantee {@code replaced} gave
     */
    Stage<C> keeping(Stage<C> replaced) {
        for (Guarantee<C> given : replaced.promised) {
            if (!givesValue(given.value())) {
                throw new IllegalStateException(Words.say(Messages.GUARANTEE_DROPPED,
                        "stage", name, "replaced", replaced.name, "guarantee", given.value()));
            }
        }
        List<Guarantee<C>> kept = promised.stream().map(given -> given.keeping(replaced.promised)).toList();
        return new Stage<>(name, step, kept, required);
    }

    @Override
    public String toString() {
        return name;
    }
}
