<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Extractor;

/**
 * How deep the runner's matcher nests a scope glob's regular expression (packages/extractors/sdk/src/runner_globs.rs),
 * for `ScopeGlobParser`. regex-syntax, its parser, counts a level for each group, alternation, sequence of more than one
 * item, repetition and bracketed class, and for a class's union of more than one member. What the matcher writes for a
 * token is a list of how many items it adds to the sequence it's in and how deep the deepest of them nests.
 *
 * @internal
 */
final class ScopeGlobNesting
{
    /**
     * The deepest a glob's regular expression may nest: regex-syntax's limit, which globset's regex compiler keeps. A
     * sequence, class or star inside alternatives nests a level more, so a glob within the alternatives' limit can still
     * nest past it (`{a{a{…},b},b}` does at 84 groups).
     */
    private const int MAX_NESTING = 250;

    /**
     * What the runner's matcher writes for each token whose writing is fixed: `?` is `[^/]` and `*` is `[^/]*`; a leading
     * `**` followed by `/` is a group of an alternation of `/?` and `.*` then `/`, and one between separators a group of
     * an alternation of `/` and `/.*` then `/`; and a trailing `/**` is `/` then `.*`.
     */
    private const array FIXED = [
        'any' => [1, 1],
        'zero-or-more' => [1, 2],
        'recursive-prefix' => [1, 4],
        'recursive-zero-or-more' => [1, 4],
        'recursive-suffix' => [2, 1],
    ];

    /**
     * What the runner's matcher writes for `token`: a literal is its UTF-8 bytes; a class is bracketed, and a union of its
     * members' bytes when more than one (a range writes its start's bytes and its end's, the last of one and the first of
     * the other a range); and alternatives are what their parser noted as it closed them.
     *
     * @return array{int, int}
     */
    private static function written(array $token): array
    {
        if ($token[0] === 'literal') {
            return [strlen($token[1]), 0];
        } elseif ($token[0] === 'class') {
            $members = 0;
            foreach ($token[2] as [$from, $to]) {
                $members += $from === $to ? strlen($from) : strlen($from) + strlen($to) - 1;
            }

            return [1, $members === 1 ? 1 : 2];
        } elseif ($token[0] === 'alternates') {
            return $token[2];
        }

        return self::FIXED[$token[0]];
    }

    /**
     * How deep `tokens` nest as the runner's matcher writes them in a sequence, a level more when that holds more than
     * one item, or null when they write nothing.
     */
    private static function sequence(array $tokens): ?int
    {
        $items = 0;
        $nesting = 0;
        foreach ($tokens as $token) {
            [$count, $depth] = self::written($token);
            $items += $count;
            $nesting = max($nesting, $depth);
        }
        if ($items === 0) {
            return null;
        } elseif ($items === 1) {
            return $nesting;
        }

        return $nesting + 1;
    }

    /**
     * What the runner's matcher writes for alternatives of `branches`: nothing when no branch writes anything, else a
     * group, holding an alternation of those that do when more than one does.
     *
     * @return array{int, int}
     */
    public static function alternates(array $branches): array
    {
        $parts = array_values(array_filter(array_map(self::sequence(...), $branches), static fn (?int $nesting) => $nesting !== null));
        if ($parts === []) {
            return [0, 0];
        } elseif (count($parts) === 1) {
            return [1, $parts[0] + 1];
        }

        return [1, max($parts) + 2];
    }

    /** Whether the runner's matcher's regular expression for `tokens`, the sequence `(?-u)^…$`, nests deeper than its parser takes. */
    public static function tooDeep(array $tokens): bool
    {
        $deepest = 0;
        foreach ($tokens as $token) {
            $deepest = max($deepest, self::written($token)[1]);
        }

        return 1 + $deepest > self::MAX_NESTING;
    }
}
