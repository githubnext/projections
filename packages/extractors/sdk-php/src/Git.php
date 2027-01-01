<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * Git as the SDK runs it to list a revision: from an argument list, through the SDK's tool runner, with this process's
 * environment.
 *
 * @internal
 */
final class Git
{
    /** The variable a Projections bridge sets to the absolute path of the Git it found outside the examined repository. */
    public const VARIABLE = 'PROJECTIONS_GIT';

    /** Its value when the bridge found no Git there: nothing that needs Git runs one by name instead. */
    public const NONE = '-';

    /** What a step that needs Git fails with when the bridge found none. */
    public const NEEDED = 'git is needed on PATH, outside the repository: install Git';

    /** Why the SDK starts Git, as the record of the programs it started says it (`Launch`). */
    public const PURPOSE = 'Reading the revision with Git';

    private function __construct() {}

    /**
     * The Git to start: the one `PROJECTIONS_GIT` names when it is set, as the runner sets it for a built-in, so no
     * lookup by name (Windows' searches the working directory first) chooses it; else `git` on `PATH`. When it is `-`,
     * the runner found no Git outside the repository, and this fails rather than run one by name.
     *
     * @throws \RuntimeException the runner found no Git
     */
    public static function program(): string
    {
        $named = getenv(self::VARIABLE);
        if ($named === self::NONE) {
            throw new \RuntimeException(self::NEEDED);
        }

        return is_string($named) && $named !== '' ? $named : 'git';
    }

    /**
     * What `git` writes to stdout for `arguments`, run in `directory`.
     *
     * @param list<string> $arguments
     *
     * @throws \RuntimeException it didn't start, or failed
     */
    public static function output(array $arguments, string $directory): string
    {
        try {
            return ToolRunner::run(self::program(), $arguments, $directory, '', getenv(), Contract::MAX_STDOUT, null, startedFor: self::PURPOSE)->stdout;
        } catch (ToolException $failed) {
            throw new \RuntimeException("Git couldn't list the revision's files in {$directory}: {$failed->getMessage()}", 0, $failed);
        }
    }
}
