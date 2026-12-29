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

    private function __construct() {}

    /**
     * The Git to start: the one `PROJECTIONS_GIT` names when it is set, as the runner sets it for a built-in, so no
     * lookup by name (Windows' searches the working directory first) chooses it; else `git` on `PATH`.
     */
    public static function program(): string
    {
        $named = getenv(self::VARIABLE);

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
            return ToolRunner::run(self::program(), $arguments, $directory, '', getenv(), Contract::MAX_STDOUT, null)->stdout;
        } catch (ToolException $failed) {
            throw new \RuntimeException("Git couldn't list the revision's files in {$directory}: {$failed->getMessage()}", 0, $failed);
        }
    }
}
