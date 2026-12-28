<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Tests;

use GitHubNext\Projections\Extractor\Tests\Assert;
use GitHubNext\Projections\Laravel\Php\Chain;
use GitHubNext\Projections\Laravel\Php\Names;
use GitHubNext\Projections\Laravel\Php\Parser;
use GitHubNext\Projections\Laravel\Php\Scope;
use GitHubNext\Projections\Laravel\Php\StmtKind;
use GitHubNext\Projections\Laravel\Php\SyntaxException;
use GitHubNext\Projections\Laravel\Schema\Files;
use GitHubNext\Projections\Laravel\Str;

require_once __DIR__ . '/Requests.php';

/**
 * How the library names migrations and finds their connection, how its PHP reader reads what migrations write, and how
 * a migration it can't read fails.
 */
final class SchemaTest
{
    public function testNamesMigrationsAndReadsTheDefaultConnection(): void
    {
        Assert::same(true, Files::inDirectory('database/migrations/2024_01_01_000000_create_users_table.php', 'database/migrations/'));
        Assert::same(false, Files::inDirectory('database/migrations/old/2020_01_01_000000_x.php', 'database/migrations/'));
        Assert::same('0001_01_01_000000_create_users_table', Files::migrationName('database/migrations/0001_01_01_000000_create_users_table.php'));
        Assert::same('pgsql', Files::defaultConnection("<?php\nreturn [\n  'default' => env('DB_CONNECTION', 'pgsql'),\n];\n"));
        Assert::same('sqlite', Files::defaultConnection("<?php return ['default' => 'sqlite'];"));
    }

    /** `Str::singular`, which names a resource's parameter (`photos` is `{photo}`), as Laravel's does. */
    public function testSingularsAreLaravels(): void
    {
        $words = [
            'photos' => 'photo',
            'people' => 'person',
            'categories' => 'category',
            'statuses' => 'status',
            'mice' => 'mouse',
            'data' => 'datum',
            'children' => 'child',
            'series' => 'series',
            'Photos' => 'Photo',
            'buses' => 'bus',
            'vertices' => 'vertex',
            'oxen' => 'ox',
            'wives' => 'wife',
        ];
        Assert::same($words, array_map(Str::singular(...), array_combine(array_keys($words), array_keys($words))));
    }

    public function testReadsAMigrationsCallsAndTheirLiterals(): void
    {
        $statements = Parser::parse("<?php\nnamespace App;\nuse Illuminate\\Support\\Facades\\Schema as S;\n\$t->string('na' . 'me', 100)->nullable()->default(['a' => true]);\n", 'm.php');
        Assert::same([StmtKind::NamespaceDeclaration, StmtKind::Use, StmtKind::Expr], array_map(static fn ($statement) => $statement->kind, $statements));
        Assert::same(['s' => 'Illuminate\\Support\\Facades\\Schema'], Names::of($statements)->imports);
        $chain = Chain::of($statements[2]->expr);
        Assert::same(true, $chain->fromVariable('t'));
        Assert::same(['string', 'nullable', 'default'], array_map(static fn ($link): string => $link->name, $chain->links));
        $scope = new Scope(Names::of($statements), [], '');
        Assert::same('name', $scope->literal($chain->links[0]->args[0]->value)?->asString());
        Assert::same('100', $scope->literal($chain->links[0]->args[1]->value)?->toText());
        Assert::same(true, $scope->literal($chain->links[2]->args[0]->value)?->get('a')?->value);
    }

    public function testAStatementItCantReadIsUnparsedButAnUnterminatedStringFails(): void
    {
        $statements = Parser::parse("<?php\n\$t->id();\nfoo(1 2);\n\$t->string('x');\n", 'm.php');
        Assert::same([StmtKind::Expr, StmtKind::Unparsed, StmtKind::Expr], array_map(static fn ($statement) => $statement->kind, $statements));
        Assert::throws(SyntaxException::class, '…', static fn () => Parser::parse("<?php\n\$t->string('x);\n", 'm.php'));
    }

    /**
     * A migration cut off right after an `if`'s condition, `depth` `if`s deep, with `tail` after it, which the Rust
     * reader panicked on (index out of bounds) reading the missing body: the apply stage fails, and the log says the
     * index the reader looked past, the token count.
     */
    private static function cutOffAfterACondition(int $depth, string $tail, int $tokens): void
    {
        $migration = "<?php\nreturn new class { function up() { if (true)" . str_repeat(' {if (true)', $depth - 1) . $tail;
        $root = Requests::repository([
            'composer.json' => '{"require": {"php": "^8.2", "laravel/framework": "^11.0"}}',
            'artisan' => "#!/usr/bin/env php\n",
            'database/migrations/2024_01_01_000000_m0.php' => $migration,
        ]);
        [$status, $report, $log] = Requests::run($root);
        Assert::same(1, $status, $log);
        Assert::json('{"summary":"The stage `laravel-schema/apply` failed with OutOfBoundsException"}', $report->failure);
        $error = "error: OutOfBoundsException: index out of bounds: the len is {$tokens} but the index is {$tokens} in ";
        Assert::same(true, str_contains($log, $error), $log);
    }

    /** 49 `if`s deep, cut right after the last one's `)`. */
    public function testAnIfCutOffAfterItsConditionFailsTheApplyStage(): void
    {
        self::cutOffAfterACondition(49, '', 253);
    }

    /** 60 `if`s deep, cut after the last one's `)` and a space. */
    public function testAnIfCutOffAfterItsConditionAndASpaceFailsTheApplyStage(): void
    {
        self::cutOffAfterACondition(60, ' ', 308);
    }

    /** 109 `if`s deep, nearer the reader's nesting limit, cut after the last one's `)` and a space. */
    public function testAnIfCutOffDeepInsideOthersFailsTheApplyStage(): void
    {
        self::cutOffAfterACondition(109, ' ', 553);
    }
}
