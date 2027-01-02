<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor\Tests;

use GitHubNext\Projections\Extractor\Guarantee;
use GitHubNext\Projections\Extractor\Pipeline;
use GitHubNext\Projections\Extractor\Stage;

/** Guarantees (decision 0231) where the conformance suite's `guarantees` family doesn't reach. */
final class PipelineTest
{
    /** A stage that records `name` in the context. */
    private static function recording(string $name, array $gives = []): Stage
    {
        return new Stage($name, static function (\ArrayObject $ran) use ($name): void {
            $ran[] = $name;
        }, $gives);
    }

    public function testAReplacementKeepsEveryCheckTheStageItReplacesDeclares(): void
    {
        $stripped = new Guarantee('typescript-public-api', 'internal-stripped');
        $checks = [
            $stripped->checked(static fn (\ArrayObject $ran): bool => in_array('strip', (array) $ran, true)),
            $stripped->checked(static fn (\ArrayObject $ran): bool => in_array('audit', (array) $ran, true)),
        ];
        $wrapped = (new Pipeline(self::recording('strip', $checks)))->replace('strip', new Stage('wrapped', static function (\ArrayObject $ran): void {
            $ran[] = 'strip';
        }, [$stripped]));
        Assert::throws(
            \UnexpectedValueException::class,
            "`wrapped` gives `typescript-public-api/guarantee/internal-stripped`, which doesn't hold once it has run",
            static fn () => $wrapped->run(new \ArrayObject()),
        );
        $ran = new \ArrayObject(['audit']);
        $wrapped->run($ran);
        Assert::same(['audit', 'strip'], (array) $ran);
    }

    public function testACheckedGuaranteeIsAnotherSoAPipelineKeepsWhatItWasMadeWith(): void
    {
        $stripped = new Guarantee('typescript-public-api', 'internal-stripped');
        $pipeline = new Pipeline(self::recording('strip', [$stripped]));
        $broken = $stripped->checked(static fn (): bool => false);
        $ran = new \ArrayObject();
        $pipeline->run($ran);
        Assert::same(['strip'], (array) $ran);
        Assert::same([[], 1], [$stripped->checks, count($broken->checks)]);
    }

    public function testALibraryThatRunsAStageItselfChecksWhatItGivesWithCheckGiven(): void
    {
        $stage = self::recording('strip', [(new Guarantee('prisma', 'tables-read'))->checked(static fn (\ArrayObject $ran): bool => count($ran) > 1)]);
        $ran = new \ArrayObject();
        ($stage->run)($ran);
        Assert::throws(\UnexpectedValueException::class, "`strip` gives `prisma/guarantee/tables-read`, which doesn't hold once it has run", static fn () => $stage->checkGiven($ran));
    }

    public function testAStageDeclaresAListOfGuarantees(): void
    {
        Assert::throws(
            \InvalidArgumentException::class,
            "A stage's needs is a list of guarantees, not string",
            static fn () => new Stage('uses', static fn () => null, needs: ['prisma/guarantee/tables-read']),
        );
    }
}
