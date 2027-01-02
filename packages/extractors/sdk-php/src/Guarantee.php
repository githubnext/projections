<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * What a stage promises the stages after it, which they may need (decision 0231): a value,
 * `<extractor>/guarantee/<name>`, and optionally checks over the shared context that say whether the promise holds. A
 * library exports its guarantees beside its stages' names, each documented with what holds once it's given, and names
 * each for that state (`internal-stripped`, not `strip`). Its value never equals a stage's name. It is immutable:
 * `checked` returns another.
 *
 * @template C
 */
final readonly class Guarantee
{
    /** What an extractor's and a guarantee's name each are: lowercase words joined by hyphens, starting with a letter. */
    private const string NAME = '/^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/D';

    /** Its extractor's name (`typescript-public-api`). */
    public string $extractor;

    /** Its own name (`internal-stripped`). */
    public string $name;

    /** Its value: its extractor, `/guarantee/` and its name (`typescript-public-api/guarantee/internal-stripped`). */
    public string $value;

    /**
     * Its checks, each of which must hold once a stage that gives it has run.
     *
     * @var list<\Closure(C): bool>
     */
    public array $checks;

    /**
     * The guarantee `name` of the extractor `extractor` (`new Guarantee('typescript-public-api', 'internal-stripped')`),
     * with `checks`, each of which must hold once a stage that gives it has run, or none.
     *
     * @param string $extractor its extractor's name: lowercase words joined by hyphens, starting with a letter
     * @param string $name its own name, as its extractor's is
     * @param callable(C): bool ...$checks
     *
     * @throws \InvalidArgumentException the extractor's or its name isn't lowercase words joined by hyphens, starting
     *     with a letter
     */
    public function __construct(string $extractor, string $name, callable ...$checks)
    {
        if (preg_match(self::NAME, $extractor) !== 1 || preg_match(self::NAME, $name) !== 1) {
            throw new \InvalidArgumentException(Words::say(Messages::GUARANTEE_NAME, ['extractor' => $extractor, 'name' => $name]));
        }
        $this->extractor = $extractor;
        $this->name = $name;
        $this->value = "{$extractor}/guarantee/{$name}";
        $this->checks = array_map(static fn (callable $check): \Closure => $check(...), array_values($checks));
    }

    /**
     * This guarantee, checked: once a stage that gives it has run, `check` says whether its promise holds of the
     * context, and the run fails, naming the stage, when it doesn't. Give one where it's cheap and meaningful. Checked
     * again, each check must hold.
     *
     * @param callable(C): bool $check
     *
     * @return self<C>
     */
    public function checked(callable $check): self
    {
        return new self($this->extractor, $this->name, ...$this->checks, ...[$check]);
    }

    /**
     * Whether each of its checks holds of `context`; one without a check always holds.
     *
     * @param C $context
     */
    public function holds(mixed $context): bool
    {
        foreach ($this->checks as $check) {
            if (!$check($context)) {
                return false;
            }
        }

        return true;
    }
}
