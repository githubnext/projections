<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Php;

use GitHubNext\Projections\Laravel\Unicode;

/**
 * The lexer's strings: single- and double-quoted strings, heredocs and nowdocs (their labels, closing indentation and
 * line breaks), where a quoted string ends, and decoding a string's escapes.
 *
 * @internal
 */
trait Strings
{
    private function singleQuoted(int $start, int $line): string
    {
        $value = '';
        $length = strlen($this->source);
        for ($at = $start + 1; $at < $length; $at++) {
            $c = $this->source[$at];
            if ($c === "'") {
                $this->advanceTo($at + 1);

                return $value;
            } elseif ($c === '\\') {
                if ($at + 1 >= $length) {
                    break;
                }
                $next = $this->source[++$at];
                $value .= $next === "'" || $next === '\\' ? $next : "\\{$next}";
            } else {
                $value .= $c;
            }
        }
        throw new SyntaxException("{$this->path}:{$line}: unterminated string");
    }

    /** @return array{string, bool} */
    private function doubleQuoted(string $quote, int $start, int $line): array
    {
        $body = substr($this->source, $start + 1);
        $end = self::closingQuote($body, $quote);
        if ($end === null) {
            throw new SyntaxException("{$this->path}:{$line}: unterminated string");
        }
        $decoded = self::decode(substr($body, 0, $end), $quote);
        $this->advanceTo($start + 1 + $end + 1);

        return $decoded;
    }

    /**
     * The label of a heredoc or nowdoc starting here, whether it is a nowdoc, and the length of its opening line.
     *
     * @return array{string, bool, int}|null
     */
    private function heredocLabel(): ?array
    {
        $rest = substr($this->source, $this->at + 3);
        $trimmed = ltrim($rest, " \t");
        $skipped = strlen($rest) - strlen($trimmed);
        if ($trimmed === '') {
            return null;
        }
        $opener = $trimmed[0];
        [$nowdoc, $quote, $body] = match ($opener) {
            "'" => [true, 1, substr($trimmed, 1)],
            '"' => [false, 1, substr($trimmed, 1)],
            default => [false, 0, $trimmed],
        };
        $label = '';
        while (isset($body[strlen($label)]) && self::nameChar($body[strlen($label)])) {
            $label .= $body[strlen($label)];
        }
        if ($label === '' || !self::nameStart($label)) {
            return null;
        }
        $after = substr($body, strlen($label));
        // A quoted label is closed by the quote it opened with.
        if ($quote === 1) {
            if (!str_starts_with($after, $opener)) {
                return null;
            }
            $after = substr($after, 1);
        }
        if (!str_starts_with($after, "\n") && !str_starts_with($after, "\r\n")) {
            return null;
        }
        $newline = str_starts_with($after, "\n") ? 1 : 2;

        return [$label, $nowdoc, 3 + $skipped + $quote * 2 + strlen($label) + $newline];
    }

    /** @return array{string, bool} */
    private function heredoc(int $line): array
    {
        [$label, $nowdoc, $opening] = $this->heredocLabel() ?? throw new \LogicException('checked by the caller');
        $bodyStart = $this->at + $opening;
        $body = substr($this->source, $bodyStart);
        // The closing label is the first line that, indentation aside, starts with it and continues with no name character.
        $offset = 0;
        $closing = null;
        foreach (self::splitInclusive($body) as $text) {
            $content = ltrim($text, " \t");
            if (str_starts_with($content, $label) && !self::nameChar(Unicode::charAt($content, strlen($label)))) {
                $closing = [$offset, strlen($text) - strlen($content)];
                break;
            }
            $offset += strlen($text);
        }
        if ($closing === null) {
            throw new SyntaxException("{$this->path}:{$line}: unterminated heredoc <<<{$label}");
        }
        [$offset, $indentation] = $closing;
        $raw = substr($body, 0, $offset);
        $raw = str_ends_with($raw, "\n") ? substr($raw, 0, -1) : $raw;
        $raw = str_ends_with($raw, "\r") ? substr($raw, 0, -1) : $raw;
        $lines = array_map(static function (string $text) use ($indentation): string {
            $removable = strlen($text) - strlen(ltrim($text, " \t"));

            return substr($text, min($removable, $indentation));
        }, explode("\n", $raw));
        $joined = implode("\n", $lines);
        $decoded = $nowdoc ? [$joined, false] : self::decode($joined, null);
        $this->advanceTo($bodyStart + $offset + $indentation + strlen($label));

        return $decoded;
    }

    /**
     * `text`'s lines, each with its `\n`, as `str::split_inclusive` gives them.
     *
     * @return list<string>
     */
    private static function splitInclusive(string $text): array
    {
        if ($text === '') {
            return [];
        }
        $lines = explode("\n", $text);
        $last = array_pop($lines);
        $lines = array_map(static fn (string $line): string => "{$line}\n", $lines);
        if ($last !== '') {
            $lines[] = $last;
        }

        return $lines;
    }

    /**
     * The offset in `body` of the `quote` that closes a double-quoted string, past escapes and the strings nested in its
     * `{$…}` interpolations.
     */
    private static function closingQuote(string $body, string $quote): ?int
    {
        $length = strlen($body);
        // The braces open in the current `{$…}` interpolation.
        $depth = 0;
        for ($index = 0; $index < $length; $index++) {
            $c = $body[$index];
            $next = $body[$index + 1] ?? '';
            if ($c === '\\' && $depth === 0) {
                $index += strlen(Unicode::charAt($body, $index + 1));
            } elseif ($c === '{' && $depth === 0 && $next === '$') {
                $depth = 1;
            } elseif ($c === '{' && $depth > 0) {
                $depth++;
            } elseif ($c === '}' && $depth > 0) {
                $depth--;
            } elseif (($c === '"' || $c === "'") && $depth > 0) {
                // A string inside an interpolation: skip to its own closing quote.
                $offset = $index + 1;
                $nested = $c === '"' ? self::closingQuote(substr($body, $offset), '"') : self::singleQuoteEnd(substr($body, $offset));
                if ($nested === null) {
                    return null;
                }
                $index = $offset + $nested;
            } elseif ($c === $quote && $depth === 0) {
                return $index;
            }
        }

        return null;
    }

    /** The offset of the `'` that closes a single-quoted string whose body is `body`, past its escapes. */
    private static function singleQuoteEnd(string $body): ?int
    {
        $escaped = false;
        for ($i = 0, $length = strlen($body); $i < $length; $i++) {
            $c = $body[$i];
            if (!$escaped && $c === "'") {
                return $i;
            }
            $escaped = !$escaped && $c === '\\';
        }

        return null;
    }

    /**
     * Decodes a double-quoted string's or heredoc's escapes; `quote` is the quote that `\` may escape. Interpolations
     * are kept as written; the second value says whether there are any.
     *
     * @return array{string, bool}
     */
    private static function decode(string $raw, ?string $quote): array
    {
        $value = '';
        $interpolated = false;
        $length = strlen($raw);
        for ($at = 0; $at < $length; $at++) {
            $c = $raw[$at];
            $next = $raw[$at + 1] ?? '';
            if ($c === '\\') {
                if ($next === '') {
                    $value .= '\\';
                    continue;
                }
                $at++;
                $value .= match ($next) {
                    'n' => "\n",
                    't' => "\t",
                    'r' => "\r",
                    'v' => "\x0B",
                    'e' => "\x1B",
                    'f' => "\x0C",
                    '0' => "\0",
                    '\\' => '\\',
                    '$' => '$',
                    default => $next === $quote ? $next : "\\{$next}",
                };
            } elseif ($c === '$' && (self::nameStart($next) || $next === '{')) {
                $interpolated = true;
                $value .= $c;
            } elseif ($c === '{' && $next === '$') {
                $interpolated = true;
                $value .= $c;
            } else {
                $value .= $c;
            }
        }

        return [$value, $interpolated];
    }
}
