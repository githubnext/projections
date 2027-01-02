package com.githubnext.projections.extractor;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.function.Predicate;

/**
 * What a stage promises the stages after it, which they may need (decision 0231): a value,
 * {@code <extractor>/guarantee/<name>}, and optionally checks of the context that say whether the promise holds. A
 * library exports its guarantees beside its stages' names, each documented with what holds once it's given, and names
 * each for that state ({@code internal-stripped}, not {@code strip}):
 *
 * <pre>{@code
 * // Holds once no internal declaration is left.
 * public static final Guarantee<Api> INTERNAL_STRIPPED = new Guarantee<>("typescript-public-api", "internal-stripped");
 * }</pre>
 *
 * <p>Its value never equals a stage's name. A stage {@linkplain Stage#gives gives} it, and a later one
 * {@linkplain Stage#needs needs} it. It is immutable: {@link #checked} returns a new guarantee.
 *
 * @param <C> the context the stages share in one run, which a check reads
 */
public final class Guarantee<C> {
    private final String value;
    /** Its checks, each of which must hold: none, its own, or those a replacement keeps. */
    private final List<Predicate<? super C>> checks;

    /**
     * The guarantee {@code name} of the extractor {@code extractor}, without a check: each is lowercase words joined by
     * hyphens, starting with a letter ({@code typescript-public-api}, {@code internal-stripped}), as a stage's
     * namespace and name are.
     *
     * @param extractor the extractor that gives it, such as {@code typescript-public-api}
     * @param name the state it promises, such as {@code internal-stripped}
     * @throws IllegalArgumentException the extractor or name isn't lowercase words joined by hyphens; the message is the
     *     SDK contract's
     */
    public Guarantee(String extractor, String name) {
        Objects.requireNonNull(extractor, "extractor");
        Objects.requireNonNull(name, "name");
        if (!ExtensionNamespace.NAME.matcher(extractor).matches() || !ExtensionNamespace.NAME.matcher(name).matches()) {
            throw new IllegalArgumentException(Words.say(Messages.GUARANTEE_NAME, "extractor", extractor, "name", name));
        }
        this.value = extractor + "/guarantee/" + name;
        this.checks = List.of();
    }

    private Guarantee(String value, List<Predicate<? super C>> checks) {
        this.value = value;
        this.checks = List.copyOf(checks);
    }

    /**
     * Its value: {@code <extractor>/guarantee/<name>}.
     *
     * @return the value
     */
    public String value() {
        return value;
    }

    /**
     * This guarantee, checked: once a stage that gives it has run, {@code check} says whether its promise holds of the
     * context, which it doesn't change, and the run fails when it doesn't. Give one where it's cheap and meaningful.
     * Checked again, each check must hold.
     *
     * @param check whether the promise holds of the context
     * @return the guarantee, with the check
     */
    public Guarantee<C> checked(Predicate<? super C> check) {
        List<Predicate<? super C>> added = new ArrayList<>(checks);
        added.add(Objects.requireNonNull(check, "check"));
        return new Guarantee<>(value, added);
    }

    /**
     * Whether it carries a check: one of its own, or those a replacement keeps.
     *
     * @return whether it does
     */
    public boolean isChecked() {
        return !checks.isEmpty();
    }

    /** Its value. */
    @Override
    public String toString() {
        return value;
    }

    /** Whether each of its checks finds its promise holds of {@code context}. */
    boolean holds(C context) {
        for (Predicate<? super C> check : checks) {
            if (!check.test(context)) {
                return false;
            }
        }
        return true;
    }

    /**
     * This guarantee, as a replacement gives it in place of a stage that gave {@code replaced}: without a check of its
     * own, it keeps every check the replaced stage declared of it, all of which must hold.
     */
    Guarantee<C> keeping(List<Guarantee<C>> replaced) {
        if (isChecked()) {
            return this;
        }
        List<Predicate<? super C>> kept = new ArrayList<>();
        for (Guarantee<C> old : replaced) {
            if (old.value.equals(value)) {
                kept.addAll(old.checks);
            }
        }
        return new Guarantee<>(value, kept);
    }
}
