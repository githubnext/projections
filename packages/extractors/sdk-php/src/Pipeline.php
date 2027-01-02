<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * Named stages over one shared context, run in order: what an extractor library runs, which a team composes with
 * stages of its own (`before`, `after`, `replace`, `without`), each returning a new pipeline. A pipeline with two
 * stages of one name, an operation on a stage it doesn't have, or a replacement that drops a guarantee the stage it
 * replaces gave, fails when it is composed; one in which a stage needs a guarantee no stage before it gives
 * (decision 0231) fails when it is checked or run, before any stage runs.
 *
 * @template C
 */
final readonly class Pipeline
{
    /** @var list<Stage<C>> Its stages, in the order they run. */
    public array $stages;

    /**
     * A pipeline of `stages`, in order.
     *
     * @param Stage<C> ...$stages
     *
     * @throws \InvalidArgumentException two have one name
     */
    public function __construct(Stage ...$stages)
    {
        $stages = array_values($stages);
        $names = [];
        foreach ($stages as $stage) {
            if (isset($names[$stage->name])) {
                throw new \InvalidArgumentException(Words::say(Messages::STAGE_DUPLICATE, [
                    'name' => $stage->name,
                    'stages' => self::listed($stages),
                ]));
            }
            $names[$stage->name] = true;
        }
        $this->stages = $stages;
    }

    /**
     * A new pipeline with `add` before the stage named `name`.
     *
     * @param Stage<C> ...$add
     *
     * @return self<C>
     *
     * @throws \InvalidArgumentException it has no such stage, or would have a name twice
     */
    public function before(string $name, Stage ...$add): self
    {
        $index = $this->index($name, 'before');

        return new self(...array_slice($this->stages, 0, $index), ...array_values($add), ...array_slice($this->stages, $index));
    }

    /**
     * A new pipeline with `add` after the stage named `name`.
     *
     * @param Stage<C> ...$add
     *
     * @return self<C>
     *
     * @throws \InvalidArgumentException it has no such stage, or would have a name twice
     */
    public function after(string $name, Stage ...$add): self
    {
        $index = $this->index($name, 'after') + 1;

        return new self(...array_slice($this->stages, 0, $index), ...array_values($add), ...array_slice($this->stages, $index));
    }

    /**
     * A new pipeline with `stage` in place of the one named `name`. A guarantee `stage` gives without a check keeps
     * every check the replaced stage declares of it, each of which must hold, so a wrapper that skips the stage it wraps
     * is still found out.
     *
     * @param Stage<C> $stage
     *
     * @return self<C>
     *
     * @throws \InvalidArgumentException it has no such stage, it would have a name twice, or `stage` doesn't give each
     *     guarantee the one it replaces gave (checked in that order)
     */
    public function replace(string $name, Stage $stage): self
    {
        $index = $this->index($name, 'in place of');
        // Made first as given, so a name it repeats fails before a guarantee it drops.
        new self(...array_slice($this->stages, 0, $index), ...[$stage], ...array_slice($this->stages, $index + 1));

        return new self(...array_slice($this->stages, 0, $index), ...[self::kept($this->stages[$index], $stage)], ...array_slice($this->stages, $index + 1));
    }

    /**
     * A new pipeline without the stage named `name`.
     *
     * @return self<C>
     *
     * @throws \InvalidArgumentException it has no such stage
     */
    public function without(string $name): self
    {
        $index = $this->index($name, 'without');

        return new self(...array_slice($this->stages, 0, $index), ...array_slice($this->stages, $index + 1));
    }

    /**
     * Fails when a stage needs a guarantee no stage before it gives: the first such need, in the order the stages run,
     * naming the first stage after it that gives it, if one does. `run` checks it before any stage runs.
     *
     * @throws \InvalidArgumentException a stage needs a guarantee no stage before it gives
     */
    public function check(): void
    {
        foreach ($this->stages as $index => $stage) {
            foreach ($stage->needs as $need) {
                if (self::given(array_slice($this->stages, 0, $index), $need->value) === null) {
                    throw new \InvalidArgumentException(self::unmet($stage, $need->value, self::given(array_slice($this->stages, $index + 1), $need->value)));
                }
            }
        }
    }

    /**
     * Checks the pipeline's guarantees (`check`), then runs each stage over `context`, in order, and once each has run,
     * the checks of the guarantees it gives (`Stage::checkGiven`).
     *
     * @param C $context
     *
     * @throws \InvalidArgumentException a stage needs a guarantee no stage before it gives
     * @throws StageFailedException a stage failed, with its error as the previous one
     * @throws \UnexpectedValueException a guarantee a stage gives doesn't hold once it has run
     */
    public function run(mixed $context): void
    {
        $this->check();
        foreach ($this->stages as $stage) {
            try {
                ($stage->run)($context);
            } catch (\Throwable $error) {
                throw new StageFailedException($stage->name, $error);
            }
            $stage->checkGiven($context);
        }
    }

    /** Where the stage named `name` is; `place` says where an operation put a stage, for the message when there is none. */
    private function index(string $name, string $place): int
    {
        foreach ($this->stages as $index => $stage) {
            if ($stage->name === $name) {
                return $index;
            }
        }
        throw new \InvalidArgumentException(Words::say(Messages::STAGE_MISSING, [
            'place' => $place,
            'name' => $name,
            'stages' => self::listed($this->stages),
        ]));
    }

    /**
     * The first of `stages` that gives the guarantee whose value is `value`, or null when none does.
     *
     * @param list<Stage<C>> $stages
     *
     * @return Stage<C>|null
     */
    private static function given(array $stages, string $value): ?Stage
    {
        foreach ($stages as $stage) {
            if ($stage->givesValue($value)) {
                return $stage;
            }
        }

        return null;
    }

    /**
     * The SDK contract's words for `stage`'s need of `guarantee`, which no stage before it gives, and `giver`, the first
     * after it that does, if one does.
     *
     * @param Stage<C> $stage
     * @param Stage<C>|null $giver
     */
    private static function unmet(Stage $stage, string $guarantee, ?Stage $giver): string
    {
        if ($giver === null) {
            return Words::say(Messages::GUARANTEE_NOT_GIVEN, ['stage' => $stage->name, 'guarantee' => $guarantee]);
        } else {
            return Words::say(Messages::GUARANTEE_GIVEN_LATER, ['stage' => $stage->name, 'guarantee' => $guarantee, 'giver' => $giver->name]);
        }
    }

    /**
     * `stage`, in place of `replaced`: each guarantee it gives without a check keeps every check `replaced` declares of
     * it.
     *
     * @param Stage<C> $replaced
     * @param Stage<C> $stage
     *
     * @return Stage<C>
     *
     * @throws \InvalidArgumentException `stage` doesn't give each guarantee `replaced` gave
     */
    private static function kept(Stage $replaced, Stage $stage): Stage
    {
        foreach ($replaced->gives as $given) {
            if (!$stage->givesValue($given->value)) {
                throw new \InvalidArgumentException(Words::say(Messages::GUARANTEE_DROPPED, [
                    'stage' => $stage->name,
                    'replaced' => $replaced->name,
                    'guarantee' => $given->value,
                ]));
            }
        }
        $changed = false;
        $gives = [];
        foreach ($stage->gives as $given) {
            $held = $given->checks === [] ? self::checksOf($replaced, $given->value) : [];
            if ($held === []) {
                $gives[] = $given;
            } else {
                $gives[] = new Guarantee($given->extractor, $given->name, ...$held);
                $changed = true;
            }
        }
        if (!$changed) {
            return $stage;
        }

        return new Stage($stage->name, $stage->run, $gives, $stage->needs);
    }

    /**
     * Every check `stage` declares of the guarantee whose value is `value`.
     *
     * @param Stage<C> $stage
     *
     * @return list<\Closure(C): bool>
     */
    private static function checksOf(Stage $stage, string $value): array
    {
        $checks = [];
        foreach ($stage->gives as $given) {
            if ($given->value === $value) {
                array_push($checks, ...$given->checks);
            }
        }

        return $checks;
    }

    /** @param list<Stage<C>> $stages */
    private static function listed(array $stages): string
    {
        return implode(', ', array_map(static fn (Stage $stage): string => $stage->name, $stages));
    }
}
