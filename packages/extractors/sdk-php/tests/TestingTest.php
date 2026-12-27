<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor\Tests;

use GitHubNext\Projections\Extractor\Schema\Entity;
use GitHubNext\Projections\Extractor\Schema\Extraction;
use GitHubNext\Projections\Extractor\Testing\Preservation;

/** The testing harness, on what an extractor's function returns. */
final class TestingTest
{
    public function testPreservationTakesWhatAnExtractorReturnsItsItemsKeyedOrTyped(): void
    {
        $composed = Preservation::compose(
            static fn (): array => ['entities' => ['service:api' => ['kind' => 'service', 'label' => 'api', 'data' => []]]],
            static fn (): Extraction => new Extraction(entities: [
                new Entity(id: 'service:db', kind: 'service', label: 'db'),
                new Entity(id: 'service:api', kind: 'service', label: 'api', data: []),
            ]),
        );
        Assert::same(['service:db'], $composed->added);
    }
}
