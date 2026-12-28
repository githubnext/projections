<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Php;

/**
 * Control flow: `if` with its `elseif`s and `else`, loops' headers and bodies (`do … while` among them), `switch`, and
 * `try` with its catches and `finally`.
 *
 * @internal
 */
trait ControlFlow
{
    /** @throws Unparsed */
    private function doStatement(): Stmt
    {
        $this->at++;
        $body = $this->body();
        if (!$this->eatWord('while')) {
            throw new Unparsed('expected `while` after a `do` block');
        }
        $header = [$this->parenthesized()];
        $this->endOfStatement();

        return $this->made(StmtKind::Loop, ['keyword' => 'do', 'header' => $header, 'body' => $body]);
    }

    /** @throws Unparsed */
    private function tryStatement(): Stmt
    {
        $this->at++;
        $body = $this->body();
        $catches = [];
        while ($this->eatWord('catch')) {
            $this->expect('(');
            $this->skipBalanced('(');
            $catches[] = $this->body();
        }
        $finally = $this->eatWord('finally') ? $this->body() : null;

        return $this->made(StmtKind::Try, ['body' => $body, 'catches' => $catches, 'finally' => $finally]);
    }

    /** @throws Unparsed */
    private function ifStatement(): Stmt
    {
        $this->at++;
        $branches = [];
        $condition = $this->parenthesized();
        $body = $this->controlBody(['elseif', 'else', 'endif']);
        $branches[] = [$condition, $body];
        $otherwise = null;
        while (true) {
            $elseIf = $this->isWord('else') && ($this->peekAt(1)?->isWord('if') ?? false);
            if ($this->eatWord('elseif') || $elseIf) {
                if ($elseIf) {
                    $this->at += 2;
                }
                $condition = $this->parenthesized();
                $body = $this->controlBody(['elseif', 'else', 'endif']);
                $branches[] = [$condition, $body];
            } elseif ($this->eatWord('else')) {
                $otherwise = $this->controlBody(['endif']);
                break;
            } else {
                break;
            }
        }
        if ($this->eatWord('endif')) {
            $this->endOfStatement();
        }

        return $this->made(StmtKind::If, ['branches' => $branches, 'otherwise' => $otherwise]);
    }

    /** @throws Unparsed */
    private function loopStatement(string $keyword): Stmt
    {
        $this->at++;
        $this->expect('(');
        $header = [];
        while (!$this->is(')')) {
            if ($this->eat(';') || $this->eat(',') || $this->eatWord('as') || $this->eat('=>') || $this->eat('&')) {
                continue;
            }
            $header[] = $this->expr(0);
        }
        $this->expect(')');
        $end = "end{$keyword}";
        if ($keyword === 'switch') {
            $body = $this->switchBody();
        } elseif ($keyword === 'while' && $this->eat(';')) {
            $body = [];
        } else {
            $body = $this->controlBody([$end]);
        }
        if ($this->eatWord($end)) {
            $this->endOfStatement();
        }

        return $this->made(StmtKind::Loop, ['keyword' => $keyword, 'header' => $header, 'body' => $body]);
    }

    /**
     * @return list<Stmt>
     *
     * @throws Unparsed
     */
    private function switchBody(): array
    {
        $alternative = $this->eat(':');
        if (!$alternative) {
            $this->expect('{');
        }
        $close = $alternative ? 'endswitch' : '}';
        $body = [];
        while (true) {
            if ($this->peek() === null) {
                throw new Unparsed('unterminated switch');
            } elseif ($this->is($close) || $this->isWord($close)) {
                if (!$alternative) {
                    $this->at++;
                }

                return $body;
            } elseif ($this->eatWord('case')) {
                $this->expr(0);
                if (!($this->eat(':') || $this->eat(';'))) {
                    throw new Unparsed('expected `:` after a case');
                }
            } elseif ($this->eatWord('default')) {
                if (!($this->eat(':') || $this->eat(';'))) {
                    throw new Unparsed('expected `:` after default');
                }
            } else {
                $body[] = $this->statement();
            }
        }
    }
}
