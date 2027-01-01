<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * A failure's summary as messages of the extractor SDKs' English catalog
 * (.decisions/0119-producer-words-are-a-catalog-beside-it.md): each an ID of packages/extractors/sdk/messages/en.json and
 * its arguments, which every SDK emits alike for the same failure, beside the summary's English, which this SDK writes
 * as it always has: it formats no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md).
 *
 * A message is `['id' => …, 'args' => […]]`, each argument text or a whole number (an exit code, a byte count), never
 * text a number is written in.
 *
 * @phpstan-type Message array{id: string, args: array<string, string|int>}
 *
 * @internal
 */
final class FailureWords
{
    /** An extractor that ended with an error the SDK has no other words for, and with the error's class (`type`). */
    public const string EXTRACTOR_FAILED = 'sdk.extractor-failed';

    public const string EXTRACTOR_FAILED_WITH_TYPE = 'sdk.extractor-failed-with-type';

    /** What the extractor was doing when a tool `Request::run` ran failed, in its author's words (`purpose`). */
    public const string PURPOSE_FAILED = 'sdk.purpose-failed';

    /** A stage of a pipeline that failed (`stage`, its name quoted as the summary quotes it), and with the error's class. */
    public const string STAGE_FAILED = 'sdk.composition-stage-failed';

    public const string STAGE_FAILED_WITH_TYPE = 'sdk.composition-stage-failed-with-type';

    /** A tool that didn't start, exited with an exit code other than 0, or that a signal stopped (`by` says how it's named). */
    public const string TOOL_NOT_STARTED = 'sdk.tool-not-started';

    public const string TOOL_EXITED = 'sdk.tool-exited';

    public const string TOOL_STOPPED = 'sdk.tool-stopped';

    /** A tool whose stdout isn't UTF-8. */
    public const string TOOL_STDOUT_NOT_UTF8 = 'sdk.tool-stdout-not-utf8';

    /** A tool that wrote more to stdout than it was allowed: `over` says which limit, and `setting` which setting raises it. */
    public const string TOOL_OUTPUT_TOO_LARGE = 'sdk.tool-output-too-large';

    /** What a failure's summary says of a tool whose stdout isn't UTF-8. */
    public const string NOT_UTF8 = 'Extractor tool stdout is not UTF-8';

    /** The most messages a failure's words have, as the schemas allow one `words` list (`maxWordsMessages`). */
    private const int MAX_WORDS = 4;

    /** The setting of a run that bounds its stdout below the extraction's limit, as this SDK names it (`Request::run`'s `maxStdout`). */
    private const string OUTPUT_SETTING = 'maxStdout';

    /** Each message whose summary also says the error's class, by the message without it. */
    private const array WITH_TYPE = [
        self::EXTRACTOR_FAILED => self::EXTRACTOR_FAILED_WITH_TYPE,
        self::STAGE_FAILED => self::STAGE_FAILED_WITH_TYPE,
    ];

    private function __construct() {}

    /**
     * The message `id` with `args`.
     *
     * @param array<string, string|int> $args
     *
     * @return Message
     */
    public static function message(string $id, array $args = []): array
    {
        return ['id' => $id, 'args' => $args];
    }

    /**
     * `said`, which ends a summary, also saying the error's class `type` when there is one; null when it can't.
     *
     * @param Message $said
     *
     * @return Message|null
     */
    public static function withType(array $said, ?string $type): ?array
    {
        if ($type === null) {
            return $said;
        } elseif (isset(self::WITH_TYPE[$said['id']])) {
            return self::message(self::WITH_TYPE[$said['id']], [...$said['args'], 'type' => $type]);
        } else {
            return null;
        }
    }

    /**
     * What a failure's summary says of `tool` (`ToolException::summaryWords`), as the SDKs' message: null for one the
     * SDK didn't word, whose words are its author's.
     *
     * @return Message|null
     */
    public static function ofTool(ToolException $tool): ?array
    {
        if ($tool instanceof ToolNotStartedException) {
            return self::message(self::TOOL_NOT_STARTED, ['tool' => $tool->tool]);
        } elseif ($tool instanceof ToolFailedException) {
            return self::ended($tool);
        } elseif ($tool instanceof ToolOutputTooLargeException) {
            return self::tooLarge($tool);
        } elseif (get_class($tool) === ToolException::class && $tool->summaryWords() === self::NOT_UTF8) {
            return self::message(self::TOOL_STDOUT_NOT_UTF8);
        } else {
            return null;
        }
    }

    /**
     * `parts` as a failure's words for a summary whose whole text is `text`, each text argument as a summary says it
     * (`FailureSummary::summarized`): null for no parts, more than `MAX_WORDS`, a part that has none (a summary partly
     * in other words has none), or a summary its bound cuts, which they'd say more than.
     *
     * @param list<Message|null> $parts
     *
     * @return list<\stdClass>|null
     */
    public static function of(array $parts, string $text): ?array
    {
        if ($parts === [] || count($parts) > self::MAX_WORDS || in_array(null, $parts, true) || !FailureSummary::fits($text)) {
            return null;
        }

        return array_map(static fn (array $part): \stdClass => (object) [
            'id' => $part['id'],
            'args' => (object) array_map(
                static fn (string|int $arg): string|int => is_string($arg) ? FailureSummary::summarized($arg) : $arg,
                $part['args'],
            ),
        ], $parts);
    }

    /**
     * How a tool that ran and failed ended: the exit code it exited with, or the signal that stopped it, by its name
     * when the summary names it (`SIGKILL`), else by its number.
     *
     * @return Message|null
     */
    private static function ended(ToolFailedException $tool): ?array
    {
        if ($tool->signal !== null) {
            $name = ToolFailedException::signalName($tool->signal);
            $by = $name === "signal {$tool->signal}" ? ['by' => 'number', 'signal' => $tool->signal] : ['by' => 'name', 'signal' => $name];

            return self::message(self::TOOL_STOPPED, ['tool' => $tool->tool, ...$by]);
        } elseif ($tool->exitCode !== null) {
            return self::message(self::TOOL_EXITED, ['tool' => $tool->tool, 'code' => $tool->exitCode]);
        } else {
            return null;
        }
    }

    /**
     * What a tool that wrote too much says: which limit it wrote past (`over`), and which setting raises it.
     *
     * @return Message
     */
    private static function tooLarge(ToolOutputTooLargeException $tool): array
    {
        $args = ['tool' => $tool->tool, 'setting' => self::OUTPUT_SETTING, 'most' => Contract::MAX_STDOUT];
        if ($tool->written === null) {
            return self::message(self::TOOL_OUTPUT_TOO_LARGE, [...$args, 'over' => 'most']);
        }
        $args += ['written' => $tool->written, 'limit' => $tool->limit];
        if ($tool->extractionLimit === null) {
            return self::message(self::TOOL_OUTPUT_TOO_LARGE, [...$args, 'over' => 'extraction']);
        } else {
            $over = $tool->written <= $tool->extractionLimit ? 'command' : 'command-and-extraction';

            return self::message(self::TOOL_OUTPUT_TOO_LARGE, [...$args, 'over' => $over, 'extraction' => $tool->extractionLimit]);
        }
    }
}
