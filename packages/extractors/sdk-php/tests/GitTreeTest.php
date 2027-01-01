<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor\Tests;

use GitHubNext\Projections\Extractor\Git;
use GitHubNext\Projections\Extractor\GitTree;

/** A commit's tree read from Git's object store: listed in byte order, its blobs read through one batch. */
final class GitTreeTest
{
    /** A repository whose index holds `files` (and, off Windows, a symbolic link `link` to `b.txt`): its Git directory and tree. */
    private static function repository(array $files): array
    {
        $root = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'projections-git-tree-' . bin2hex(random_bytes(8));
        mkdir($root);
        foreach ($files as $name => $bytes) {
            $path = $root . DIRECTORY_SEPARATOR . $name;
            if (!is_dir(dirname($path))) {
                mkdir(dirname($path), 0o777, true);
            }
            file_put_contents($path, $bytes);
        }
        if (PHP_OS_FAMILY !== 'Windows') {
            symlink('b.txt', $root . '/link');
        }
        self::git($root, ['init', '-q']);
        self::git($root, ['add', '-A']);
        $tree = trim(self::git($root, ['write-tree']));

        return [$root, $root . DIRECTORY_SEPARATOR . '.git', $tree];
    }

    /** What `git` writes for `arguments` in `root`, with no system or global configuration. */
    private static function git(string $root, array $arguments): string
    {
        $environment = [...getenv(), 'GIT_CONFIG_NOSYSTEM' => '1', 'GIT_CONFIG_GLOBAL' => PHP_OS_FAMILY === 'Windows' ? 'NUL' : '/dev/null'];
        $process = proc_open(['git', '-C', $root, ...$arguments], [1 => ['pipe', 'w']], $pipes, null, $environment);
        $output = stream_get_contents($pipes[1]);
        fclose($pipes[1]);
        Assert::same(0, proc_close($process), 'git ' . implode(' ', $arguments));

        return (string) $output;
    }

    /** Removes `path` and everything under it, Git's read-only objects included. */
    private static function remove(string $path): void
    {
        if (is_dir($path) && !is_link($path)) {
            foreach (array_diff(scandir($path) ?: [], ['.', '..']) as $entry) {
                self::remove($path . DIRECTORY_SEPARATOR . $entry);
            }
            rmdir($path);
        } else {
            if (!is_link($path)) {
                chmod($path, 0o644);
            }
            unlink($path);
        }
    }

    public function testTheTreeListsItsFilesInByteOrder(): void
    {
        [$root, $directory, $tree] = self::repository(['b.txt' => 'b', 'C.txt' => 'C', 'dir/a.txt' => 'a', 'dir-x' => 'x']);
        try {
            $expected = ['C.txt', 'b.txt', 'dir-x', 'dir/a.txt'];
            if (PHP_OS_FAMILY !== 'Windows') {
                $expected[] = 'link';
            }
            Assert::same($expected, (new GitTree($directory, $tree))->files());
        } finally {
            self::remove($root);
        }
    }

    public function testAReadReturnsAFilesBytesAndRefusesALinkOrAMissingPath(): void
    {
        [$root, $directory, $tree] = self::repository(['b.txt' => "line\n\0bytes", 'dir/a.txt' => 'nested']);
        try {
            $files = new GitTree($directory, $tree);
            Assert::same("line\n\0bytes", $files->read('b.txt', 100));
            Assert::same('nested', $files->read('dir/a.txt', 100));
            Assert::throws(\RuntimeException::class, 'Cannot open extractor input missing.txt', static fn () => $files->read('missing.txt', 100));
            if (PHP_OS_FAMILY !== 'Windows') {
                Assert::throws(\RuntimeException::class, 'Not a regular file: link', static fn () => $files->read('link', 100));
            }
        } finally {
            self::remove($root);
        }
    }

    public function testABlobOverTheLimitIsRefusedAndTheNextReadStaysInStep(): void
    {
        $large = str_repeat('0123456789', 20000);
        [$root, $directory, $tree] = self::repository(['large.txt' => $large, 'small.txt' => 'small']);
        try {
            $files = new GitTree($directory, $tree);
            Assert::throws(\RuntimeException::class, 'Cannot read extractor input large.txt: exceeds 1000 bytes', static fn () => $files->read('large.txt', 1000));
            Assert::same('small', $files->read('small.txt', 1000));
            Assert::same($large, $files->read('large.txt', strlen($large)));
        } finally {
            self::remove($root);
        }
    }

    public function testABadTreeOrDirectoryIsRefused(): void
    {
        Assert::throws(\InvalidArgumentException::class, 'repository.git.tree must be a Git object ID', static fn () => new GitTree('.git', 'HEAD'));
        Assert::throws(\InvalidArgumentException::class, 'repository.git.tree must be a Git object ID', static fn () => new GitTree('.git', str_repeat('g', 40)));
        Assert::throws(\InvalidArgumentException::class, 'A git-objects request names no repository.git.directory', static fn () => new GitTree('', str_repeat('0', 40)));
    }

    public function testTheGitProjectionsGitNamesIsTheOneStartedWhateverPathHolds(): void
    {
        [$root, $directory, $tree] = self::repository(['b.txt' => 'b']);
        $path = getenv('PATH');
        $named = getenv(Git::VARIABLE);
        try {
            $machine = self::machineGit((string) $path);
            // The runner names the machine's Git by its path, so an empty PATH still finds it.
            putenv(Git::VARIABLE . '=' . $machine);
            putenv('PATH=');
            Assert::same('b', (new GitTree($directory, $tree))->read('b.txt', 16));
            // One it names that isn't there is never passed over for another on PATH.
            putenv('PATH=' . $path);
            putenv(Git::VARIABLE . '=' . $root . DIRECTORY_SEPARATOR . 'no-such-git');
            Assert::throws(\RuntimeException::class, "Could not start git, which reading the revision needs", static fn () => (new GitTree($directory, $tree))->files());
        } finally {
            putenv('PATH=' . $path);
            putenv($named === false ? Git::VARIABLE : Git::VARIABLE . '=' . $named);
            self::remove($root);
        }
    }

    public function testTheNamedGitRunsAndNeverTheOneOnPath(): void
    {
        if (PHP_OS_FAMILY === 'Windows') {
            return;
        }
        [$root, $directory, $tree] = self::repository(['b.txt' => 'b']);
        $named = getenv(Git::VARIABLE);
        // A stand-in at a path nowhere on PATH, which still holds the machine's Git.
        $stub = $root . DIRECTORY_SEPARATOR . 'stand-in-git';
        $marker = $stub . '.ran';
        file_put_contents($stub, "#!/bin/sh\ntouch '{$marker}'\nexit 1\n");
        chmod($stub, 0o755);
        try {
            putenv(Git::VARIABLE . '=' . $stub);
            try {
                (new GitTree($directory, $tree))->files();
            } catch (\RuntimeException) {
            }
            Assert::same(true, is_file($marker), 'the named Git ran');
        } finally {
            putenv($named === false ? Git::VARIABLE : Git::VARIABLE . '=' . $named);
            self::remove($root);
        }
    }

    public function testNoGitFoundRefusesRatherThanRunningOneByName(): void
    {
        [$root, $directory, $tree] = self::repository(['b.txt' => 'b']);
        $named = getenv(Git::VARIABLE);
        try {
            // The runner says it found no Git outside the repository: one on PATH never runs in its place.
            putenv(Git::VARIABLE . '=' . Git::NONE);
            Assert::throws(\RuntimeException::class, Git::NEEDED, static fn () => (new GitTree($directory, $tree))->files());
        } finally {
            putenv($named === false ? Git::VARIABLE : Git::VARIABLE . '=' . $named);
            self::remove($root);
        }
    }

    /** The first `git` on `path`. */
    private static function machineGit(string $path): string
    {
        foreach (explode(PATH_SEPARATOR, $path) as $directory) {
            foreach (PHP_OS_FAMILY === 'Windows' ? ['git.exe'] : ['git'] as $name) {
                $file = $directory . DIRECTORY_SEPARATOR . $name;
                if ($directory !== '' && is_file($file)) {
                    return $file;
                }
            }
        }
        throw new \RuntimeException('no git on PATH');
    }
}
