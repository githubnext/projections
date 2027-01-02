<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * A named stage of a pipeline: an operation over the context its stages share, run in the pipeline's order. Its name
 * is its extractor's namespace and its own (`laravel/routes`), public API a team composes its own stages around. It may
 * say what it requires of earlier stages and what it promises later ones as guarantees (decision 0231): it `needs` one
 * an earlier stage `gives`, rather than relying on the order or names of the stages.
 *
 * @template C
 */
final readonly class Stage
{
    /** What it does over the shared context; what it throws fails the run, naming the stage. */
    public \Closure $run;

    /**
     * The guarantees it gives the stages after it, whose checks run once it has run.
     *
     * @var list<Guarantee<C>>
     */
    public array $gives;

    /**
     * The guarantees it needs a stage before it to give; only their values count.
     *
     * @var list<Guarantee<C>>
     */
    public array $needs;

    /**
     * A stage named `name` that runs `run`, giving the stages after it `gives` and needing a stage before it to give
     * `needs`.
     *
     * @param string $name its name: nonempty, and once in a pipeline
     * @param callable(C): void $run what it does over the shared context
     * @param list<Guarantee<C>> $gives the guarantees it gives the stages after it
     * @param list<Guarantee<C>> $needs the guarantees it needs a stage before it to give
     *
     * @throws \InvalidArgumentException it has no name, or what it gives or needs isn't a list of guarantees
     */
    public function __construct(public string $name, callable $run, array $gives = [], array $needs = [])
    {
        if ($name === '') {
            throw new \InvalidArgumentException('A stage needs a name');
        }
        $this->run = $run(...);
        $this->gives = self::guarantees($gives, 'gives');
        $this->needs = self::guarantees($needs, 'needs');
    }

    /** Whether it gives the guarantee whose value is `value`. */
    public function givesValue(string $value): bool
    {
        foreach ($this->gives as $given) {
            if ($given->value === $value) {
                return true;
            }
        }

        return false;
    }

    /**
     * Runs the checks of each guarantee it gives, once it has run over `context`: what `Pipeline::run` does after each
     * stage, and what a library that runs its stages itself calls after each.
     *
     * @param C $context
     *
     * @throws \UnexpectedValueException a check finds its guarantee doesn't hold
     */
    public function checkGiven(mixed $context): void
    {
        foreach ($this->gives as $given) {
            if (!$given->holds($context)) {
                throw new \UnexpectedValueException(Words::say(Messages::GUARANTEE_BROKEN, ['stage' => $this->name, 'guarantee' => $given->value]));
            }
        }
    }

    /**
     * `declared`, what a stage gives or needs (`field`), as a list.
     *
     * @param array<mixed> $declared
     *
     * @return list<Guarantee<C>>
     */
    private static function guarantees(array $declared, string $field): array
    {
        foreach ($declared as $guarantee) {
            if (!$guarantee instanceof Guarantee) {
                throw new \InvalidArgumentException("A stage's {$field} is a list of guarantees, not " . get_debug_type($guarantee));
            }
        }

        return array_values($declared);
    }
}
