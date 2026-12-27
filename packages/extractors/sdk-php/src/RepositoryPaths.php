<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * Paths in the examined revision (the paths-and-processes tier, docs/contracts/extractors.md#conformance):
 * repository-relative paths that never leave the repository, and files read without following a symbolic link. PHP
 * can't open a file relative to a held directory, so a read checks each component without following it, opens the
 * file, and reads it only when what it opened is the very file it checked (its device and inode): a component swapped
 * for a link in between leads elsewhere, to another file, and the read is refused (decision 0086).
 *
 * @internal
 */
final class RepositoryPaths
{
    /** How much of a file one read takes. */
    private const int READ_CHUNK_BYTES = 64 * 1024;

    private function __construct() {}

    /** Whether this is Windows, where `\` separates a path's segments too and a `:` names a drive or a stream. */
    private static function windows(): bool
    {
        return PHP_OS_FAMILY === 'Windows';
    }

    /** @return list<string> */
    private static function split(string $path): array
    {
        return preg_split(self::windows() ? '~[/\\\\]~' : '~/~', $path) ?: [$path];
    }

    /** Whether `path` holds a NUL or starts at a root, or on Windows holds a `:` anywhere. */
    private static function leavesAtOnce(string $path): bool
    {
        return str_contains($path, "\0") || str_starts_with($path, '/') || (self::windows() && (str_starts_with($path, '\\') || str_contains($path, ':')));
    }

    private static function outside(string $relative): ExtractorInputException
    {
        return new ExtractorInputException("Path must stay within the repository: {$relative}", $relative);
    }

    /**
     * The segments of the repository-relative `relative`, without `.` and empty ones.
     *
     * @return list<string>
     *
     * @throws ExtractorInputException it leaves the repository
     */
    public static function segments(string $relative): array
    {
        $segments = array_values(array_filter(self::split($relative), static fn (string $segment): bool => $segment !== '' && $segment !== '.'));
        if (self::leavesAtOnce($relative) || in_array('..', $segments, true)) {
            throw self::outside($relative);
        }

        return $segments;
    }

    /**
     * `relative`, a path in the project `project` (repository-relative, `''` for the root), as a repository-relative
     * `/`-separated path, joined lexically: each `..` climbs one directory, out of the project if it must, but never out
     * of the repository.
     *
     * @throws ExtractorInputException it leaves the repository
     */
    public static function join(string $project, string $relative): string
    {
        if (self::leavesAtOnce($project) || self::leavesAtOnce($relative)) {
            throw self::outside($relative);
        }
        $parts = [];
        foreach ([...self::split($project), ...self::split($relative)] as $part) {
            if ($part === '' || $part === '.') {
                continue;
            } elseif ($part === '..') {
                if ($parts === []) {
                    throw self::outside($relative);
                }
                array_pop($parts);
            } else {
                $parts[] = $part;
            }
        }

        return implode('/', $parts);
    }

    /**
     * The file or directory `relative` (repository-relative) names under `root`, checked segment by segment: every
     * parent is a directory, none is a symbolic link (on Windows a junction too), and the path itself exists and isn't
     * one, unless `allowMissing`. An error's path is `given`, the path as the extractor gave it.
     *
     * @throws ExtractorInputException it is refused, saying why
     */
    public static function resolve(string $root, string $relative, bool $allowMissing, string $given): string
    {
        $segments = self::segments($relative);
        if ($segments === []) {
            if (!is_dir($root) && !$allowMissing) {
                throw new ExtractorInputException("Cannot access extractor input {$relative}", $given);
            }
            return $root;
        }
        $cursor = $root;
        foreach ($segments as $index => $segment) {
            $cursor .= DIRECTORY_SEPARATOR . $segment;
            $entry = @lstat($cursor);
            if ($entry === false) {
                if ($allowMissing) {
                    return $root . DIRECTORY_SEPARATOR . implode(DIRECTORY_SEPARATOR, $segments);
                }
                throw new ExtractorInputException("Cannot access extractor input {$relative}", $given);
            }
            $last = $index === count($segments) - 1;
            if (self::isLink($cursor, $entry)) {
                throw new ExtractorInputException("Extractor input may not traverse symlinks: {$relative}", $given);
            } elseif (!$last && ($entry['mode'] & 0o170000) !== 0o040000) {
                throw new ExtractorInputException("Extractor input parent must be a directory: {$relative}", $given);
            }
        }

        return $cursor;
    }

    /** Whether `path`, which `lstat` saw as `entry`, is a symbolic link, or on Windows a junction. */
    private static function isLink(string $path, array $entry): bool
    {
        return ($entry['mode'] & 0o170000) === 0o120000 || is_link($path) || (self::windows() && @readlink($path) !== false);
    }

    /**
     * The bytes of the regular file `relative` (repository-relative) under `root`, at most `maxBytes`, never through a
     * link at any component below `root`, even one swapped in after the path was checked.
     *
     * @throws ExtractorInputException a component is a link, or isn't a directory
     * @throws \RuntimeException it can't be read, isn't the file checked, isn't a regular file, or holds more
     */
    public static function readBeneath(string $root, string $relative, int $maxBytes, string $given): string
    {
        $path = self::resolve($root, $relative, false, $given);
        $checked = @lstat($path);
        if ($checked !== false && ($checked['mode'] & 0o170000) !== 0o100000) {
            throw new \RuntimeException("Not a regular file: {$path}");
        }
        $handle = $checked === false ? false : @fopen($path, 'rb');
        if ($handle === false) {
            throw new \RuntimeException("Cannot open {$path}");
        }
        try {
            $opened = fstat($handle);
            if ($opened === false || ($opened['mode'] & 0o170000) !== 0o100000) {
                throw new \RuntimeException("Not a regular file: {$path}");
            }
            // The file opened is the one checked, unless a component became a link in between and led elsewhere.
            if ($opened['ino'] === 0 || $opened['dev'] !== $checked['dev'] || $opened['ino'] !== $checked['ino']) {
                throw new ExtractorInputException("Extractor input changed while it was read, through a link: {$relative}", $given);
            }
            if ($opened['size'] > $maxBytes) {
                throw new \RuntimeException("{$path} exceeds {$maxBytes} bytes");
            }
            // Read to the end, a chunk past the bound at most: the file may grow while it is read.
            $data = '';
            while (!feof($handle)) {
                $chunk = fread($handle, self::READ_CHUNK_BYTES);
                if ($chunk === false) {
                    throw new \RuntimeException("Cannot read {$path}");
                }
                $data .= $chunk;
                if (strlen($data) > $maxBytes) {
                    throw new \RuntimeException("{$path} exceeded {$maxBytes} bytes while reading");
                }
            }

            return $data;
        } finally {
            fclose($handle);
        }
    }
}
