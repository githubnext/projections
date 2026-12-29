<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Routes\Router;

use GitHubNext\Projections\Extractor\Extractor;
use GitHubNext\Projections\Extractor\ExtractorFailedException;
use GitHubNext\Projections\Laravel\Php\Lexer;
use GitHubNext\Projections\Laravel\Php\Parser;
use GitHubNext\Projections\Laravel\Php\Stmt;
use GitHubNext\Projections\Laravel\Php\SyntaxException;
use GitHubNext\Projections\Laravel\Php\Token;
use GitHubNext\Projections\Laravel\Php\TokenKind;

/**
 * PHP source the router reads: its statements, or a failure that says where a source the reader can't go past ends.
 *
 * @internal
 */
final class Source
{
    /** Statements whose header, in parentheses, comes before their body. */
    private const array HEADERS = ['foreach', 'for', 'while', 'if', 'elseif', 'catch', 'switch', 'declare'];

    /** Statements whose keyword alone comes before their body. */
    private const array BODIES = ['try', 'do', 'else', 'finally'];

    private function __construct() {}

    /**
     * The statements of PHP `source`, read from `path`; `subject` names it in a failure (the file's path, or what a
     * macro expands to).
     *
     * @return list<Stmt>
     *
     * @throws SyntaxException source the lexer can't read
     * @throws ExtractorFailedException it ends right after a statement's header or keyword, before its body, which the
     *     reader can't go past
     */
    public static function parse(string $source, string $path, ?string $subject = null): array
    {
        try {
            return Parser::parse($source, $path);
        } catch (\OutOfBoundsException) {
            throw Extractor::fail(($subject ?? $path) . ' ' . self::unfinished(Lexer::lex($source, $path)));
        }
    }

    /**
     * What a source the reader can't go past ends with, from its `tokens`: a statement's header (`foreach (...)`) or
     * keyword (`try`) whose body never comes.
     *
     * @param list<Token> $tokens
     */
    private static function unfinished(array $tokens): string
    {
        $tokens = array_values(array_filter($tokens, static fn (Token $token): bool => $token->kind !== TokenKind::DocComment));
        $at = count($tokens) - 1;
        if ($at >= 0 && $tokens[$at]->is(')')) {
            // Back over the header's parentheses to the keyword before them.
            for ($depth = 0; $at >= 0; $at--) {
                if ($tokens[$at]->is(')')) {
                    $depth++;
                } elseif ($tokens[$at]->is('(')) {
                    $depth--;
                }
                if ($depth === 0) {
                    break;
                }
            }
            $keyword = $tokens[$at - 1] ?? null;
            if ($keyword?->kind === TokenKind::Name && in_array(strtolower($keyword->text), self::HEADERS, true)) {
                $word = strtolower($keyword->text);
                $article = in_array($word[0], ['a', 'e', 'i', 'o', 'u'], true) ? 'an' : 'a';

                return "ends after {$article} `{$word}` header, before its body";
            }
        } elseif ($at >= 0 && $tokens[$at]->kind === TokenKind::Name && in_array(strtolower($tokens[$at]->text), self::BODIES, true)) {
            return 'ends after `' . strtolower($tokens[$at]->text) . '`, before its body';
        }

        return "ends before a statement's body";
    }

}
