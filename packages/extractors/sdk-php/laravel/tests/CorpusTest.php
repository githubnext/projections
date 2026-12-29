<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Tests;

use GitHubNext\Projections\Extractor\Tests\Assert;

require_once __DIR__ . '/Requests.php';

/**
 * The differential corpus the Rust library's output was captured over before it was removed (its README): each case
 * extracts, or fails in the same words, as the Rust library did, with the same warnings and log, with the built-in's
 * composition and with one of macros.
 */
final class CorpusTest
{
    /** How many extractor processes run at once. */
    private const int PROCESSES = 8;

    private static function corpus(string $path = ''): string
    {
        return Requests::fixtures('corpus' . ($path === '' ? '' : "/{$path}"));
    }

    /**
     * A JSON value as the comparison reads it: an exact number (`{"exactNumber": "…"}`, which the Rust SDK writes) as
     * the number, and object keys in any order.
     */
    private static function normalized(mixed $value): mixed
    {
        if (!is_array($value)) {
            return $value;
        } elseif (array_keys($value) === ['exactNumber'] && is_string($value['exactNumber'])) {
            $text = $value['exactNumber'];

            return preg_match('/^-?\d+$/', $text) === 1 && (string) (int) $text === $text ? (int) $text : (float) $text;
        }
        $value = array_map(self::normalized(...), $value);
        if (!array_is_list($value)) {
            ksort($value, SORT_STRING);
        }

        return $value;
    }

    /** The extraction JSON `text` as the comparison reads it (`normalized`), its items in order of ID. */
    private static function extraction(string $text): array
    {
        $extraction = self::normalized(json_decode($text, true, 512, JSON_THROW_ON_ERROR));
        foreach (['entities', 'relationships'] as $items) {
            usort($extraction[$items], static fn (array $a, array $b): int => strcmp(self::utf16($a['id']), self::utf16($b['id'])));
        }

        return $extraction;
    }

    /** `id` in UTF-16, whose bytes sort as the Engine orders IDs. */
    private static function utf16(string $id): string
    {
        return (string) preg_replace_callback('/./su', static function (array $match): string {
            $bytes = array_values((array) unpack('C*', $match[0]));
            $code = count($bytes) === 1 ? $bytes[0] : $bytes[0] & (0xFF >> (count($bytes) + 1));
            foreach (array_slice($bytes, 1) as $byte) {
                $code = ($code << 6) | ($byte & 0x3F);
            }
            if ($code < 0x10000) {
                return pack('n', $code);
            }
            $code -= 0x10000;

            return pack('nn', 0xD800 | ($code >> 10), 0xDC00 | ($code & 0x3FF));
        }, $id);
    }

    /** A diagnostic as the Rust SDK displays it: `path:line: message`, or its message. */
    private static function shown(mixed $diagnostic): string
    {
        if (!is_object($diagnostic)) {
            return (string) $diagnostic;
        }
        $at = $diagnostic->path ?? null;
        if ($at !== null && isset($diagnostic->line)) {
            $at .= ":{$diagnostic->line}";
        }

        return $at === null ? (string) ($diagnostic->message ?? '') : "{$at}: " . ($diagnostic->message ?? '');
    }

    /**
     * A case made whole: its repository, an empty one, or a cut's, with its file cut off at the offset.
     *
     * @param array{string, int}|null $cut
     */
    private static function root(?string $repository, ?array $cut): string
    {
        if ($cut !== null) {
            [$source, $offset] = $cut;
            [$repository, $path] = explode('/', $source, 2);
            $files = [];
            $base = self::corpus("repositories/{$repository}");
            $entries = new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($base, \FilesystemIterator::SKIP_DOTS));
            foreach ($entries as $entry) {
                $relative = str_replace('\\', '/', substr($entry->getPathname(), strlen($base) + 1));
                $files[$relative] = (string) file_get_contents($entry->getPathname());
            }
            $files[$path] = substr($files[$path], 0, $offset);

            return Requests::repository($files);
        } elseif ($repository === null) {
            return Requests::repository([]);
        } else {
            return self::corpus("repositories/{$repository}");
        }
    }

    /**
     * Runs each job (`[program, request]`) as an extractor process, eight at a time, and gives what each published, its
     * exit status and its log, by the job's key.
     *
     * @param array<string, array{string, string}> $jobs
     *
     * @return array<string, array{int, string, string}>
     */
    private static function processes(array $jobs): array
    {
        $done = [];
        $running = [];
        $queue = $jobs;
        while ($queue !== [] || $running !== []) {
            while ($queue !== [] && count($running) < self::PROCESSES) {
                $key = array_key_first($queue);
                [$program, $request] = $queue[$key];
                unset($queue[$key]);
                $out = (string) tempnam(sys_get_temp_dir(), 'projections-corpus-');
                $log = (string) tempnam(sys_get_temp_dir(), 'projections-corpus-');
                $process = proc_open([PHP_BINARY, '-n', '-d', 'memory_limit=-1', $program], [0 => ['pipe', 'r'], 1 => ['file', $out, 'w'], 2 => ['file', $log, 'w']], $pipes);
                fwrite($pipes[0], $request);
                fclose($pipes[0]);
                $running[$key] = [$process, $out, $log];
            }
            foreach ($running as $key => [$process, $out, $log]) {
                $status = proc_get_status($process);
                if (!$status['running']) {
                    proc_close($process);
                    $done[$key] = [$status['exitcode'], (string) file_get_contents($out), (string) file_get_contents($log)];
                    unlink($out);
                    unlink($log);
                    unset($running[$key]);
                }
            }
            usleep(1000);
        }

        return $done;
    }

    /**
     * What a run wrote, as the goldens hold it: the extraction (`json`) or the failure in words (`txt`), the warnings
     * one a line, and the lines it logged.
     *
     * @param array{int, string, string} $run
     *
     * @return array<string, mixed>
     */
    private static function written(array $run): array
    {
        [$status, $stdout, $log] = $run;
        $published = json_decode($stdout, false, 512, JSON_THROW_ON_ERROR);
        $warnings = implode('', array_map(static fn (mixed $warning): string => self::shown($warning) . "\n", $published->warnings ?? []));
        unset($published->warnings);
        if ($status === 0) {
            return ['json' => json_encode($published, JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION), 'warnings' => $warnings, 'diagnostics' => $log];
        }
        $failure = $published->failure;
        $stop = preg_match('/[.!?:]$/', $failure->summary) === 1 ? '' : '.';
        $text = $failure->summary . (isset($failure->first) ? "{$stop} First: " . self::shown($failure->first) : '') . "\n";
        // The program's own error, with its stack, ends the log; the Rust library's held only what came before it.
        $at = str_starts_with($log, 'error: ') ? 0 : strpos($log, "\nerror: ");

        return ['txt' => $text, 'warnings' => $warnings, 'diagnostics' => $at === false ? $log : substr($log, 0, $at === 0 ? 0 : $at + 1)];
    }

    private static function golden(string $name, string $suffix): ?string
    {
        $path = self::corpus("goldens/{$name}.{$suffix}");

        return is_file($path) ? (string) file_get_contents($path) : null;
    }

    /**
     * Runs every case (its name, root and inputs) with the built-in's program and the macros composition's, and checks
     * each against its goldens: a case's `.macros` goldens, or its own when the composition wrote the same.
     *
     * @param array<string, array{string, object}> $cases
     */
    private static function check(array $cases): void
    {
        $programs = ['' => dirname(__DIR__, 2) . '/cmd/laravel-schema/main.php', '.macros' => __DIR__ . '/corpus-macros.php'];
        $jobs = [];
        foreach ($cases as $name => [$root, $inputs]) {
            foreach ($programs as $variant => $program) {
                $jobs["{$name}{$variant}"] = [$program, Requests::json($root, $inputs)];
            }
        }
        foreach (self::processes($jobs) as $run => $result) {
            $golden = self::golden($run, 'warnings') !== null ? $run : explode('.', $run, 2)[0];
            $actual = self::written($result);
            $json = self::golden($golden, 'json');
            if ($json !== null) {
                Assert::same(true, isset($actual['json']), "{$run} fails: " . ($actual['txt'] ?? ''));
                Assert::same(self::extraction($json), self::extraction($actual['json']), $run);
            } else {
                Assert::same(self::golden($golden, 'txt'), $actual['txt'] ?? 'an extraction', $run);
            }
            Assert::same(self::golden($golden, 'warnings'), $actual['warnings'], "{$run} warnings");
            Assert::same(self::golden($golden, 'diagnostics') ?? '', $actual['diagnostics'], "{$run} diagnostics");
        }
    }

    public function testEveryCaseExtractsAsTheRustLibraryDid(): void
    {
        $cases = [];
        foreach (json_decode((string) file_get_contents(self::corpus('cases.json')), false, 512, JSON_THROW_ON_ERROR)->cases as $case) {
            $cases[$case->name] = [self::root($case->repository, null), $case->inputs];
        }
        self::check($cases);
    }

    public function testEveryCutOffFileExtractsAsTheRustLibraryDid(): void
    {
        $cases = [];
        foreach (json_decode((string) file_get_contents(self::corpus('cuts.json')), true, 512, JSON_THROW_ON_ERROR) as $name => $cut) {
            $cases[$name] = [self::root(null, $cut), new \stdClass()];
        }
        self::check($cases);
    }
}
