<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor\Tests;

use GitHubNext\Projections\Extractor\Contract;
use GitHubNext\Projections\Extractor\FailureSummary;
use GitHubNext\Projections\Extractor\Json;
use GitHubNext\Projections\Extractor\Request;
use GitHubNext\Projections\Extractor\StageFailedException;
use GitHubNext\Projections\Extractor\Summaries;
use GitHubNext\Projections\Extractor\ToolException;
use GitHubNext\Projections\Extractor\ToolFailedException;
use GitHubNext\Projections\Extractor\ToolNotStartedException;
use GitHubNext\Projections\Extractor\ToolOutputTooLargeException;

/** Tools `Request::run` runs: from an argument list, with the environment granted, their output bounded. */
final class ToolsTest
{
    private static function request(bool $trusted, array $execution = []): Request
    {
        return Request::read(Json::encode([
            'protocolVersion' => 0,
            'projection' => ['id' => 'tools', 'definition' => ['id' => 'tools', 'execution' => (object) $execution]],
            'repository' => [
                'mode' => 'materialized',
                'root' => sys_get_temp_dir(),
                'revision' => ['kind' => 'commit', 'ref' => 'HEAD', 'commit' => str_repeat('0', 40), 'dirty' => false],
            ],
            'capabilities' => ['trusted' => $trusted, 'network' => false],
        ]));
    }

    /** PHP itself, the one tool every platform the tests run on has. */
    private static function php(Request $request, string $code, string $stdin = '', ?int $maxStdout = null): string
    {
        return $request->run(PHP_BINARY, ['-n', '-r', $code], stdin: $stdin, maxStdout: $maxStdout)->stdout;
    }

    public function testARunRunsTheToolWithItsArgumentsAndStdin(): void
    {
        Assert::same('<a b>', self::php(self::request(true), 'echo "<", stream_get_contents(STDIN), ">";', 'a b'));
    }

    public function testEveryRunIsTrusted(): void
    {
        $request = self::request(false);
        Assert::same(true, $request->trusted());
        $request->requireTrust();
        Assert::same('1', $request->run(PHP_BINARY, ['-n', '-r', 'echo 1;'], requireTrust: true)->stdout);
    }

    public function testAToolHasTheBaseEnvironmentAndOnlyTheVariablesGrantedIt(): void
    {
        putenv('PROJECTIONS_TEST_GRANTED=yes');
        putenv('PROJECTIONS_TEST_WITHHELD=no');
        $code = 'echo getenv("PROJECTIONS_TEST_GRANTED"), "/", var_export(getenv("PROJECTIONS_TEST_WITHHELD"), true), "/", getenv("TZ");';
        Assert::same('yes/false/UTC', self::php(self::request(true, ['environment' => ['PROJECTIONS_TEST_GRANTED']]), $code));
    }

    public function testAFailedToolSaysHowItEndedAndTheEndOfWhatItWrote(): void
    {
        $failed = Assert::throws(ToolFailedException::class, '…', static fn () => self::request(true)->run(PHP_BINARY, ['-n', '-r', 'fwrite(STDERR, str_repeat("x\n", 40000) . "last line"); exit(3);'], purpose: "Reading\nthe schema"));
        Assert::same(3, $failed->exitCode);
        Assert::same('Reading the schema', $failed->purpose);
        Assert::same(true, str_starts_with($failed->stderr, ToolFailedException::OMITTED) && str_ends_with($failed->stderr, "x\nlast line"));
        Assert::same(true, str_starts_with($failed->getMessage(), PHP_BINARY . ' exited with exit code 3: '));
    }

    public function testAToolOverItsLimitFailsSayingWhichSettingRaisesIt(): void
    {
        $over = Assert::throws(ToolOutputTooLargeException::class, '…', static fn () => self::php(self::request(true, ['maxOutputBytes' => 10]), 'echo str_repeat("a", 11);'));
        Assert::same(11, $over->written);
        Assert::same(true, str_contains($over->getMessage(), 'set execution.maxOutputBytes to at least 11'), $over->getMessage());
        Assert::same('ab', self::php(self::request(true), 'echo "ab";', maxStdout: 2));
    }

    public function testAToolThatIsntThereDoesntStart(): void
    {
        Assert::throws(ToolNotStartedException::class, 'Could not start projections-no-such-tool', static fn () => self::request(true)->run('projections-no-such-tool'));
    }

    public function testAToolThatClosesItsOutputStillReadsAllOfItsInput(): void
    {
        $input = str_repeat('x', 1024 * 1024);
        $code = 'fclose(STDOUT); fclose(STDERR); exit(strlen(stream_get_contents(STDIN)) === 1024 * 1024 ? 0 : 5);';
        Assert::same('', self::request(true)->run(PHP_BINARY, ['-n', '-r', $code], stdin: $input)->stdout);
    }

    /** `error`'s failure summary and its words, the SDKs' messages, as JSON writes them (`null` for none). */
    private static function worded(\Throwable $error, Summaries $summaries = Summaries::Sdk): array
    {
        [$summary, $words] = FailureSummary::withWords($error, $summaries);

        return [$summary, Json::encode($words)];
    }

    public function testAFailedToolsWordsAreItsPurposeThenHowItEnded(): void
    {
        $failed = Assert::throws(ToolFailedException::class, '…', static fn () => self::request(true)->run(PHP_BINARY, ['-n', '-r', 'exit(3);'], purpose: " Fetching\n the packages "));
        $tool = Json::encode(PHP_BINARY);
        Assert::same(['Fetching the packages failed: ' . PHP_BINARY . ' exited with exit code 3',
            '[{"id":"sdk.purpose-failed","args":{"purpose":"Fetching the packages"}},{"id":"sdk.tool-exited","args":{"tool":' . $tool . ',"code":3}}]'], self::worded($failed));
        // Messages the extractor chose to share are its own words.
        Assert::same('null', self::worded($failed, Summaries::Messages)[1]);
        $unstarted = new StageFailedException('restore', Assert::throws(ToolNotStartedException::class, '…', static fn () => self::request(true)->run('projections-no-such-tool')));
        Assert::same(['The stage `restore` failed: Could not start projections-no-such-tool',
            '[{"id":"sdk.composition-stage-failed","args":{"stage":"`restore`"}},{"id":"sdk.tool-not-started","args":{"tool":"projections-no-such-tool"}}]'], self::worded($unstarted));
        // A `ToolException` of the extractor's own says its author's words, which have no message of ours.
        Assert::same('null', self::worded(new ToolException('It broke', 'make', 'make broke'))[1]);
    }

    public function testAToolASignalStoppedSaysWhichByItsNameOrItsNumber(): void
    {
        Assert::same(['make was stopped by SIGKILL', '[{"id":"sdk.tool-stopped","args":{"tool":"make","by":"name","signal":"SIGKILL"}}]'], self::worded(new ToolFailedException('make', null, 9, '', '')));
        Assert::same(['make was stopped by signal 200', '[{"id":"sdk.tool-stopped","args":{"tool":"make","by":"number","signal":200}}]'], self::worded(new ToolFailedException('make', null, 200, '', '')));
    }

    public function testAToolOverItsRunsLimitSaysWhichSettingRaisesItAsTheSdksMessage(): void
    {
        $over = Assert::throws(ToolOutputTooLargeException::class, '…', static fn () => self::request(true, ['maxOutputBytes' => 2000])->run(PHP_BINARY, ['-n', '-r', 'echo str_repeat("x", 1500);'], maxStdout: 1000));
        Assert::same(true, str_contains($over->getMessage(), 'which its maxStdout sets: set maxStdout to at least 1500'), $over->getMessage());
        Assert::same('[{"id":"sdk.tool-output-too-large","args":{"tool":' . Json::encode(PHP_BINARY) . ',"setting":"maxStdout","most":' . Contract::MAX_STDOUT
            . ',"written":1500,"limit":1000,"over":"command","extraction":2000}}]', self::worded($over)[1]);
    }

    public function testASummaryCutToItsBoundHasNoWordsWhichWouldSayMore(): void
    {
        Assert::same(2, count(Json::decode(self::worded(new ToolFailedException('make', 3, null, '', '', 'Building'))[1])));
        foreach ([new ToolFailedException('make', 3, null, '', '', str_repeat('Building ', 120)), new ToolFailedException(str_repeat('x', 1000), 3, null, '', '')] as $cut) {
            [$summary, $words] = self::worded($cut);
            Assert::same(true, str_ends_with($summary, "\u{2026}"), $summary);
            Assert::same('null', $words);
        }
    }

    public function testASizeIsSaidInWholeTenthsWithAHalfRoundedUpAsTheCatalogSaysIt(): void
    {
        $mebibyte = 1024 * 1024;
        foreach ([[1310720, 1153433, '1.3 MiB', '1.1 MiB'], [3 * $mebibyte, 2097151, '3 MiB', '2.0 MiB']] as [$limit, $written, $limitSize, $writtenSize]) {
            $message = (new ToolOutputTooLargeException('make', $limit, $written))->getMessage();
            Assert::same(true, str_contains($message, "{$written} bytes ({$writtenSize})") && str_contains($message, "{$limit} bytes ({$limitSize})"), $message);
        }
    }
}
