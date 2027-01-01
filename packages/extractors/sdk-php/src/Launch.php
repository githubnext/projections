<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * The PHP SDK starts programs through one recorded place, so a run lists what that code started: `Launch::start`, which
 * the tool runner (`Request::run`) and the SDK's own Git start theirs through. Each start is recorded (`Launch::started`):
 * the program as started, the purpose its code gave, the directory it ran in and how it ended. When the runner asks
 * (`Launch::REPORT_STARTED`), the extractor reports the record beside its extraction or failure report as `started`
 * (docs/contracts/extractor-started.md), which the runner adds to its own. The record is an audit trail of that code,
 * not a guarantee: what those programs start, and what third-party libraries start internally, is invisible to it.
 *
 * Run a tool with `Request::run`; use `Launch::start` only for what that can't run, such as a program the extractor
 * speaks to while it runs.
 */
final class Launch
{
    /**
     * The variable the runner sets, to `1`, when it reads `started` beside the extraction or failure report: without
     * it, an extractor reports nothing, as a runner that doesn't read the name would reject it.
     */
    public const string REPORT_STARTED = 'PROJECTIONS_REPORT_STARTED';

    /** The most starts one extraction reports: the latest, as a run's log keeps the latest. */
    public const int MAX_STARTED = 100;

    /** The most characters of a start's program, purpose, directory or reason reported, so a report stays small. */
    private const int MAX_FIELD_CHARACTERS = 512;

    /** How long to wait between asking whether a program has ended, in microseconds. */
    private const int POLL_MICROSECONDS = 1_000;

    /** The signal `stop` sends unless told another: the one that asks a program to end. */
    private const int SIGTERM = 15;

    /** The outcomes a start has. */
    private const string RUNNING = 'running';
    private const string EXITED = 'exited';
    private const string ENDED = 'ended';
    private const string NOT_STARTED = 'not-started';
    private const string STOPPED = 'stopped';

    /**
     * The latest `MAX_STARTED` starts, oldest first, each updated in place as its launch says how it ended.
     *
     * @var list<\stdClass>
     */
    private static array $starts = [];

    /**
     * The first status `proc_get_status` gave that said the program isn't running: the only one whose exit code is its
     * own.
     *
     * @var array<string, mixed>|null
     */
    private ?array $ended = null;

    /** @param resource $process */
    private function __construct(private readonly mixed $process, private readonly \stdClass $start) {}

    /**
     * Starts `command` (an argument list, never run through a shell), as `proc_open` does with `descriptors`, `pipes`,
     * `directory`, `environment` and `options`, for `purpose`, recorded as started: its program as `program` names it
     * (the file the extractor found for `command[0]`, when it found one), else as `command[0]` names it, and its
     * directory, this process's when `directory` is null. A command that doesn't start is recorded with why, and
     * throws.
     *
     * @param list<string> $command the program and its arguments
     * @param array<int, mixed> $descriptors as `proc_open` takes them
     * @param array<int, resource>|null $pipes set to the pipes `descriptors` asked for, as `proc_open` sets them
     * @param string|null $purpose why it starts, in a few words (as `Request::run` takes them); null or blank for none
     * @param array<string, string>|null $environment its whole environment; null for this process's
     * @param array<string, mixed> $options as `proc_open` takes them, over `bypass_shell`
     * @param string|null $program the file the extractor found for `command[0]`, recorded in its place; null for none
     *
     * @throws \RuntimeException it didn't start
     */
    public static function start(
        array $command,
        array $descriptors,
        ?array &$pipes,
        ?string $purpose = null,
        ?string $directory = null,
        ?array $environment = null,
        array $options = [],
        ?string $program = null,
    ): self {
        $start = self::record($program ?? (string) ($command[0] ?? ''), $purpose, $directory);
        $warning = null;
        // Why it didn't start is PHP's warning, caught here whatever handler the extractor set.
        set_error_handler(static function (int $level, string $message) use (&$warning): bool {
            $warning = $message;

            return true;
        });
        try {
            $process = proc_open($command, $descriptors, $pipes, $directory, $environment, [...$options, 'bypass_shell' => true]);
        } catch (\Throwable $error) {
            self::set($start, self::NOT_STARTED, null, $error->getMessage());
            throw $error;
        } finally {
            restore_error_handler();
        }
        if (!is_resource($process)) {
            $reason = $warning ?? "Could not start {$start->program}";
            self::set($start, self::NOT_STARTED, null, $reason);
            throw new \RuntimeException($reason);
        }

        return new self($process, $start);
    }

    /**
     * Records that `program`, for `purpose` in `directory` (this process's when null), couldn't start, for `reason`:
     * refused by a lookup of the extractor's own before it reached `start`.
     */
    public static function notStarted(string $program, ?string $purpose, ?string $directory, string $reason): void
    {
        self::set(self::record($program, $purpose, $directory), self::NOT_STARTED, null, $reason);
    }

    /**
     * The programs this process started, oldest first, as `started` carries them: at most `MAX_STARTED`, the latest.
     * Each has its `program`, its `purpose` (absent when its code gave none), its absolute `directory` and its
     * `outcome`: `running` (not seen to end), `exited` with its `exitCode`, `ended` without one (a signal) or
     * `not-started`, each with a `reason`, or `stopped` by the code that started it.
     *
     * @return list<array<string, string|int>>
     */
    public static function started(): array
    {
        return array_map(
            static fn (\stdClass $start): array => array_filter((array) $start, static fn (mixed $value): bool => $value !== null),
            self::$starts,
        );
    }

    /** Whether the runner asked for `started`: `REPORT_STARTED` is `1`. */
    public static function reporting(): bool
    {
        return getenv(self::REPORT_STARTED) === '1';
    }

    /**
     * The process, as `proc_open` gave it: to read more of it than these methods say. End it only through them
     * (`close`), so the record says how it ended.
     *
     * @return resource
     */
    public function process(): mixed
    {
        return $this->process;
    }

    /**
     * `proc_get_status` of the program, the record saying how it ended once it has: once it has, its `exitcode`,
     * `signaled` and `termsig` are those of the status that first said so, every time.
     *
     * @return array<string, mixed>
     */
    public function status(): array
    {
        if ($this->ended !== null) {
            return $this->ended;
        }
        $status = proc_get_status($this->process);
        if (!$status['running']) {
            $this->ended = $status;
            $this->sayEnded($status);
        }

        return $status;
    }

    /**
     * Waits for the program to end, which the record says: its last status.
     *
     * @return array<string, mixed>
     */
    public function wait(): array
    {
        $status = $this->status();
        while ($status['running']) {
            usleep(self::POLL_MICROSECONDS);
            $status = $this->status();
        }

        return $status;
    }

    /**
     * Stops the program with `signal`, as `proc_terminate` does, recorded as stopped by the code that started it (it
     * wrote too much, or isn't needed any more). Close it after.
     */
    public function stop(int $signal = self::SIGTERM): void
    {
        proc_terminate($this->process, $signal);
        self::set($this->start, self::STOPPED, null, null);
    }

    /**
     * Waits for the program to end and closes it, as `proc_close` does (close the pipes you read first): its exit
     * code, or -1 when it ended without one.
     */
    public function close(): int
    {
        $status = $this->wait();
        proc_close($this->process);

        return $status['signaled'] ? -1 : (int) $status['exitcode'];
    }

    /**
     * Says how the program ended, from `status`, the first that said it isn't running, unless the code that started it
     * stopped it.
     *
     * @param array<string, mixed> $status
     */
    private function sayEnded(array $status): void
    {
        if ($this->start->outcome === self::STOPPED) {
            return;
        }
        if ($status['signaled']) {
            self::set($this->start, self::ENDED, null, "ended by signal {$status['termsig']}");
        } elseif ($status['exitcode'] >= 0) {
            self::set($this->start, self::EXITED, (int) $status['exitcode'], null);
        } else {
            self::set($this->start, self::ENDED, null, 'ended without an exit status');
        }
    }

    /**
     * Records a start of `program` for `purpose` in `directory` (this process's when null, and relative to it when
     * relative), running until its end is said.
     */
    private static function record(string $program, ?string $purpose, ?string $directory): \stdClass
    {
        $purpose = $purpose === null ? '' : trim($purpose);
        $start = (object) [
            'program' => self::cut($program),
            'purpose' => $purpose === '' ? null : self::cut($purpose),
            'directory' => self::cut(self::absolute($directory)),
            'outcome' => self::RUNNING,
            'exitCode' => null,
            'reason' => null,
        ];
        self::$starts[] = $start;
        if (count(self::$starts) > self::MAX_STARTED) {
            self::$starts = array_slice(self::$starts, -self::MAX_STARTED);
        }

        return $start;
    }

    /** Says how `start` ended. */
    private static function set(\stdClass $start, string $outcome, ?int $exitCode, ?string $reason): void
    {
        $start->outcome = $outcome;
        $start->exitCode = $exitCode;
        $start->reason = $reason === null ? null : self::cut($reason);
    }

    /** `directory` as an absolute path: this process's directory when null or empty, and relative to it when relative. */
    private static function absolute(?string $directory): string
    {
        $current = getcwd();
        $current = $current === false ? '.' : $current;
        if ($directory === null || $directory === '' || $directory === '.') {
            return $current;
        }
        $windows = PHP_OS_FAMILY === 'Windows';
        $absolute = $windows ? preg_match('~^(?:[A-Za-z]:[\\\\/]|[\\\\/])~', $directory) === 1 : str_starts_with($directory, '/');
        if ($absolute) {
            return $directory;
        }

        return rtrim($current, '/\\') . DIRECTORY_SEPARATOR . $directory;
    }

    /** `text` as well-formed UTF-8, cut to `MAX_FIELD_CHARACTERS` characters with an ellipsis. */
    private static function cut(string $text): string
    {
        $text = Text::wellFormed($text);
        if (preg_match_all('/./su', $text) <= self::MAX_FIELD_CHARACTERS) {
            return $text;
        }
        preg_match('/^.{' . self::MAX_FIELD_CHARACTERS . '}/su', $text, $kept);

        return $kept[0] . "\u{2026}";
    }
}
