<?php

declare(strict_types=1);

namespace GitHubNext\Projections\PhpApi\Parse;

use GitHubNext\Projections\PhpApi\CallableSignature;
use GitHubNext\Projections\PhpApi\ClassConstant;
use GitHubNext\Projections\PhpApi\ClassKind;
use GitHubNext\Projections\PhpApi\ClassLike;
use GitHubNext\Projections\PhpApi\Declaration;
use GitHubNext\Projections\PhpApi\Declared;
use GitHubNext\Projections\PhpApi\Doc;
use GitHubNext\Projections\PhpApi\EnumCase;
use GitHubNext\Projections\PhpApi\FunctionDeclaration;
use GitHubNext\Projections\PhpApi\Method;
use GitHubNext\Projections\PhpApi\Modifiers;
use GitHubNext\Projections\PhpApi\NamespaceConstant;
use GitHubNext\Projections\PhpApi\Parameter;
use GitHubNext\Projections\PhpApi\Property;
use GitHubNext\Projections\PhpApi\Visibility;

/**
 * Reads the declarations of one PHP file from its tokens: namespaces, classes, interfaces, traits and enums with their
 * members, functions and namespace constants. Bodies are skipped, balanced, without being read; a declaration inside a
 * control block (`if (! function_exists('collect')) { function collect() … }`) is read as the file's own.
 */
final class Parser
{
    /** Symbols that open a bracketed group. */
    private const array OPENERS = ['(', '[', '{', '#['];

    /** Symbols that close a bracketed group. */
    private const array CLOSERS = [')', ']', '}'];

    /** Control structures whose parenthesized condition comes before their block. */
    private const array CONDITIONED = ['if', 'elseif', 'while', 'for', 'foreach', 'switch', 'catch', 'declare'];

    /** Control structures whose block follows their keyword. */
    private const array UNCONDITIONED = ['else', 'try', 'finally', 'do'];

    /** The keywords that end an alternative-syntax block (`endif;`). */
    private const array ENDINGS = ['endif', 'endwhile', 'endfor', 'endforeach', 'endswitch', 'enddeclare'];

    /** The constructor's name, whose promoted parameters are properties too. */
    private const string CONSTRUCTOR = '__construct';

    private int $i = 0;
    private string $namespace = '';
    /** @var list<Declaration> */
    private array $found = [];

    /** @param list<Token> $tokens */
    private function __construct(private readonly array $tokens) {}

    /**
     * The declarations of a file's `tokens`, in order.
     *
     * @param list<Token> $tokens
     *
     * @return list<Declaration>
     *
     * @throws ParseException a file this parser can't read, naming the line
     */
    public static function declarations(array $tokens): array
    {
        $parser = new self($tokens);
        $parser->statements(false);

        return $parser->found;
    }

    private function peek(int $offset): ?Token
    {
        return $this->tokens[$this->i + $offset] ?? null;
    }

    private function at(string $text): bool
    {
        return $this->peek(0)?->is($text) ?? false;
    }

    private function line(): int
    {
        $token = $this->peek(0) ?? ($this->tokens === [] ? null : $this->tokens[count($this->tokens) - 1]);

        return $token?->line ?? 1;
    }

    private function error(string $message): ParseException
    {
        return new ParseException($this->line(), $message);
    }

    private function eat(string $text): bool
    {
        $found = $this->at($text);
        if ($found) {
            $this->i++;
        }

        return $found;
    }

    private function expect(string $text): void
    {
        if ($this->eat($text)) {
            return;
        }
        $token = $this->peek(0);
        $found = $token === null ? 'the end of the file' : "`{$token->text}`";
        throw $this->error("expected `{$text}`, found {$found}");
    }

    private function name(): Token
    {
        $token = $this->peek(0);
        if ($token !== null && $token->kind === TokenKind::Name) {
            $this->i++;
            return $token;
        }
        throw $this->error('expected a name');
    }

    private static function opens(Token $token): bool
    {
        return $token->kind === TokenKind::Symbol && in_array($token->text, self::OPENERS, true);
    }

    private static function closes(Token $token): bool
    {
        return $token->kind === TokenKind::Symbol && in_array($token->text, self::CLOSERS, true);
    }

    /**
     * The tokens up to the first of `stops` outside brackets, which is left unread; brackets are read through balanced.
     * Fails at the end of the file.
     *
     * @param list<string> $stops
     *
     * @return list<Token>
     */
    private function until(array $stops): array
    {
        $start = $this->i;
        $depth = 0;
        while (true) {
            $token = $this->peek(0);
            if ($token === null) {
                $at = $this->tokens[min($start, count($this->tokens) - 1)];
                throw new ParseException($at->line, 'a declaration or statement is never ended');
            }
            if ($depth === 0) {
                foreach ($stops as $stop) {
                    if ($token->is($stop)) {
                        return array_slice($this->tokens, $start, $this->i - $start);
                    }
                }
            }
            if (self::opens($token)) {
                $depth++;
            } elseif (self::closes($token)) {
                if ($depth === 0) {
                    throw $this->error("unexpected `{$token->text}`");
                }
                $depth--;
            }
            $this->i++;
        }
    }

    /**
     * A bracketed group from its opener past its closer; its inner tokens.
     *
     * @return list<Token>
     */
    private function group(): array
    {
        $opener = $this->peek(0) ?? throw $this->error('expected a bracket');
        $closer = match ($opener->text) {
            '(' => ')',
            '[', '#[' => ']',
            '{' => '}',
            default => throw $this->error('expected a bracket'),
        };
        $this->i++;
        $inner = $this->until([$closer]);
        $this->i++;

        return $inner;
    }

    /** The doc comment on the tokens from `start` to the current one: the last, nearest the declaration. */
    private function doc(int $start): Doc
    {
        $end = min($this->i + 1, count($this->tokens));
        for ($index = $end - 1; $index >= $start; $index--) {
            if ($this->tokens[$index]->doc !== null) {
                return Doc::read($this->tokens[$index]->doc);
            }
        }

        return Doc::read(null);
    }

    /**
     * The attribute groups at the current token (`#[A, B(1)]`), each attribute written alone (`#[A]`, `#[B(1)]`).
     *
     * @return list<string>
     */
    private function attributes(): array
    {
        $found = [];
        while ($this->at('#[')) {
            foreach (self::split($this->group()) as $part) {
                if ($part !== []) {
                    $found[] = '#[' . Printer::expression($part) . ']';
                }
            }
        }

        return $found;
    }

    /**
     * `tokens` split at its commas outside brackets.
     *
     * @param list<Token> $tokens
     *
     * @return list<list<Token>>
     */
    private static function split(array $tokens): array
    {
        $parts = [];
        $depth = 0;
        $start = 0;
        foreach ($tokens as $index => $token) {
            if ($token->kind !== TokenKind::Symbol) {
                continue;
            } elseif (in_array($token->text, self::OPENERS, true)) {
                $depth++;
            } elseif (in_array($token->text, self::CLOSERS, true)) {
                $depth = max(0, $depth - 1);
            } elseif ($depth === 0 && $token->text === ',') {
                $parts[] = array_slice($tokens, $start, $index - $start);
                $start = $index + 1;
            }
        }
        $parts[] = array_slice($tokens, $start);

        return $parts;
    }

    /**
     * The names of a list (`extends A, \B\C`), as written.
     *
     * @param list<Token> $tokens
     *
     * @return list<string>
     */
    private static function names(array $tokens): array
    {
        $names = [];
        foreach ($tokens as $token) {
            if ($token->kind === TokenKind::Name) {
                $names[] = $token->text;
            }
        }

        return $names;
    }

    private function statements(bool $block): void
    {
        while (true) {
            $token = $this->peek(0);
            if ($token === null && $block) {
                throw $this->error('a block is never closed');
            } elseif ($token === null) {
                return;
            } elseif ($token->is('}')) {
                if (!$block) {
                    throw $this->error('unexpected `}`');
                }
                $this->i++;
                return;
            }
            $this->statement();
        }
    }

    private function statement(): void
    {
        $start = $this->i;
        $attributes = $this->attributes();
        $modifiers = new Modifiers();
        while ($this->classModifier($modifiers)) {
        }
        $token = $this->peek(0) ?? throw $this->error('attributes or modifiers declare nothing');
        $next = $this->peek(1);
        $nextIsName = $next !== null && $next->kind === TokenKind::Name;
        $declaresClass = $token->is('class') || $token->is('interface') || $token->is('trait') || ($token->is('enum') && $nextIsName);
        if ($declaresClass && $nextIsName) {
            $this->classLike($start, $attributes, $modifiers);
            return;
        }
        $namedFunction = $nextIsName || (($next?->is('&') ?? false) && $this->peek(2)?->kind === TokenKind::Name);
        if ($token->is('function') && $namedFunction) {
            $this->function($start, $attributes);
        } elseif ($token->is('namespace') && ($nextIsName || ($next?->is('{') ?? false))) {
            $this->namespace();
        } elseif ($token->is('const')) {
            $this->namespaceConstants($start, $attributes);
        } else {
            $this->controlOrExpression();
        }
    }

    private function classModifier(Modifiers $modifiers): bool
    {
        // `readonly` only modifies a class it comes before; `readonly function` is a call to a function so named.
        $applies = function (int $offset): bool {
            $token = $this->peek($offset);
            return $token !== null && ($token->is('class') || $token->is('abstract') || $token->is('final') || $token->is('readonly'));
        };
        if ($this->at('abstract') && $applies(1)) {
            $modifiers->abstract = true;
        } elseif ($this->at('final') && $applies(1)) {
            $modifiers->final = true;
        } elseif ($this->at('readonly') && $applies(1)) {
            $modifiers->readonly = true;
        } else {
            return false;
        }
        $this->i++;

        return true;
    }

    private function namespace(): void
    {
        $this->i++;
        $name = $this->peek(0)?->kind === TokenKind::Name ? ltrim($this->name()->text, '\\') : '';
        if ($this->eat(';')) {
            $this->namespace = $name;
            return;
        }
        $this->expect('{');
        $this->namespace = $name;
        $this->statements(true);
        $this->namespace = '';
    }

    private function atAny(array $keywords): bool
    {
        foreach ($keywords as $keyword) {
            if ($this->at($keyword)) {
                return true;
            }
        }

        return false;
    }

    private function controlOrExpression(): void
    {
        if ($this->atAny(self::CONDITIONED)) {
            $this->i++;
            if ($this->at('(')) {
                $this->group();
            }
            $this->body();
            return;
        } elseif ($this->atAny(self::UNCONDITIONED)) {
            $this->i++;
            $this->body();
            return;
        } elseif ($this->eat('{')) {
            $this->statements(true);
            return;
        } elseif ($this->atAny(self::ENDINGS)) {
            $this->i++;
            $this->eat(';');
            return;
        }
        $next = $this->peek(1);
        $label = $this->at('case') || ($this->at('default') && $next !== null && ($next->is(':') || $next->is(';')));
        if ($label) {
            $this->i++;
            $this->label();
            return;
        }
        // Anything else is an expression or a statement this extractor doesn't read (`use`, `return`, `echo`).
        $this->until([';', '}']);
        $this->eat(';');
    }

    /**
     * The rest of a `switch`'s `case` or `default` label, past its `:` (or `;`): the statements after it are read on
     * their own. A ternary's `:` in the case's value doesn't end it.
     */
    private function label(): void
    {
        $ternaries = 0;
        while (true) {
            $this->until([':', ';', '?']);
            $ends = $this->at(';') || ($this->at(':') && $ternaries === 0);
            if ($this->at('?')) {
                $ternaries++;
            } elseif (!$ends) {
                $ternaries--;
            }
            $this->i++;
            if ($ends) {
                return;
            }
        }
    }

    /**
     * A control structure's body: a block read as statements, the `:` of the alternative syntax, or nothing (a single
     * statement follows and is read on its own).
     */
    private function body(): void
    {
        if ($this->eat('{')) {
            $this->statements(true);
            return;
        }
        $this->eat(':');
        $this->eat(';');
    }

    /** @param list<string> $attributes */
    private function declared(int $start, Token $name, array $attributes): Declared
    {
        return new Declared($name->text, $name->line, $this->doc($start), $attributes);
    }

    private function push(ClassLike|FunctionDeclaration|NamespaceConstant $item): void
    {
        $this->found[] = new Declaration($this->namespace, $item);
    }

    /** @param list<string> $attributes */
    private function function(int $start, array $attributes): void
    {
        $this->i++;
        $byReference = $this->eat('&');
        $name = $this->name();
        $declared = $this->declared($start, $name, $attributes);
        $callable = $this->callable($byReference);
        if ($this->at('{')) {
            $this->group();
        } else {
            $this->expect(';');
        }
        $this->push(new FunctionDeclaration($declared, $callable));
    }

    /** @param list<string> $attributes */
    private function namespaceConstants(int $start, array $attributes): void
    {
        $this->i++;
        $line = $this->line();
        foreach (self::split($this->until([';'])) as $part) {
            $at = self::position($part, '=') ?? throw new ParseException($line, 'a constant has no value');
            if ($at !== 1) {
                throw new ParseException($line, 'a constant has no name');
            }
            $declared = $this->declared($start, $part[0], $attributes);
            $this->push(new NamespaceConstant($declared, Printer::expression(array_slice($part, $at + 1))));
        }
        $this->expect(';');
    }

    /**
     * Where the first token that is `text` is in `tokens`.
     *
     * @param list<Token> $tokens
     */
    private static function position(array $tokens, string $text): ?int
    {
        foreach ($tokens as $index => $token) {
            if ($token->is($text)) {
                return $index;
            }
        }

        return null;
    }

    /** @param list<string> $attributes */
    private function classLike(int $start, array $attributes, Modifiers $modifiers): void
    {
        $keyword = $this->name();
        $kind = ClassKind::named(strtolower($keyword->text)) ?? throw $this->error('expected a class');
        $name = $this->name();
        $class = new ClassLike($this->declared($start, $name, $attributes), $kind, $modifiers);
        if ($kind === ClassKind::Enum && $this->eat(':')) {
            $class->backing = Printer::type($this->until(['implements', '{']));
        }
        if ($this->eat('extends')) {
            $class->extends = self::names($this->until(['implements', '{']));
        }
        if ($this->eat('implements')) {
            $class->implements = self::names($this->until(['{']));
        }
        $this->expect('{');
        $this->classBody($class);
        $this->push($class);
    }

    private function classBody(ClassLike $class): void
    {
        while (true) {
            $start = $this->i;
            $attributes = $this->attributes();
            if ($this->eat('}')) {
                return;
            } elseif ($this->peek(0) === null) {
                throw $this->error("the body of {$class->declared->name} is never closed");
            } elseif ($this->eat('use')) {
                array_push($class->traits, ...self::names($this->until([';', '{'])));
                if ($this->at('{')) {
                    $this->group();
                } else {
                    $this->expect(';');
                }
                continue;
            } elseif ($this->at('case') && $this->peek(1)?->kind === TokenKind::Name) {
                $this->i++;
                $name = $this->name();
                $declared = $this->declared($start, $name, $attributes);
                $value = $this->eat('=') ? Printer::expression($this->until([';'])) : null;
                $this->expect(';');
                $class->members[] = new EnumCase($declared, $value);
                continue;
            }
            $modifiers = $this->memberModifiers();
            if ($this->eat('const')) {
                $this->classConstants($class, $start, $attributes, $modifiers);
            } elseif ($this->eat('function')) {
                $byReference = $this->eat('&');
                $name = $this->name();
                $declared = $this->declared($start, $name, $attributes);
                $callable = $this->callable($byReference);
                if ($this->at('{')) {
                    $this->group();
                } else {
                    $this->expect(';');
                }
                $class->members[] = new Method($declared, $modifiers, $callable);
                array_push($class->members, ...self::promotedProperties($declared, $callable));
            } else {
                $this->properties($start, $attributes, $modifiers, $class);
            }
        }
    }

    /** @param list<string> $attributes */
    private function classConstants(ClassLike $class, int $start, array $attributes, Modifiers $modifiers): void
    {
        $line = $this->line();
        // A type before the first name types every constant declared with it (`const string A = 'a', B = 'b'`).
        $sharedType = null;
        foreach (self::split($this->until([';'])) as $part) {
            $at = self::position($part, '=') ?? throw new ParseException($line, 'a constant has no value');
            if ($at === 0) {
                throw new ParseException($line, 'a constant has no name');
            }
            $name = $part[$at - 1];
            $writtenType = array_slice($part, 0, $at - 1);
            if ($writtenType !== []) {
                $sharedType = Printer::type($writtenType);
            }
            $declared = $this->declared($start, $name, $attributes);
            $class->members[] = new ClassConstant($declared, $modifiers, $sharedType, Printer::expression(array_slice($part, $at + 1)));
        }
        $this->expect(';');
    }

    /**
     * One or more properties declared together (`public int $a = 1, $b;`), or one with hooks.
     *
     * @param list<string> $attributes
     */
    private function properties(int $start, array $attributes, Modifiers $modifiers, ClassLike $class): void
    {
        $typeStart = $this->i;
        while (($token = $this->peek(0)) !== null && $token->kind !== TokenKind::Variable && !$token->is(';') && !$token->is('}')) {
            $this->i++;
        }
        $writtenType = array_slice($this->tokens, $typeStart, $this->i - $typeStart);
        while (true) {
            $variable = $this->peek(0);
            if ($variable === null || $variable->kind !== TokenKind::Variable) {
                throw $this->error('expected a property, method, constant or trait');
            }
            $this->i++;
            $declared = $this->declared($start, $variable, $attributes);
            $default = $this->eat('=') ? Printer::expression($this->until([',', ';', '{'])) : null;
            $hooks = $this->at('{') ? $this->hooks() : null;
            $class->members[] = new Property($declared, $modifiers, $writtenType === [] ? null : Printer::type($writtenType), $default, $hooks, false);
            if ($this->eat(',')) {
                continue;
            } elseif ($this->peek(0)?->kind !== TokenKind::Variable) {
                $this->eat(';');
                return;
            }
        }
    }

    /**
     * The properties a constructor's promoted parameters declare (`public function __construct(public readonly string
     * $id)`), each a member of its own after the constructor: shown by its own visibility, whatever the constructor's,
     * and kept or left out by `Api::retain` on its own, while the constructor's signature still lists its parameter.
     *
     * @return list<Property>
     */
    private static function promotedProperties(Declared $declared, CallableSignature $callable): array
    {
        if (strlen($declared->name) !== strlen(self::CONSTRUCTOR) || strcasecmp($declared->name, self::CONSTRUCTOR) !== 0) {
            return [];
        }
        $properties = [];
        foreach ($callable->parameters as $parameter) {
            if ($parameter->promotion !== null) {
                $properties[] = new Property(
                    new Declared($parameter->name, $parameter->line, clone $parameter->doc, $parameter->attributes),
                    $parameter->promotion,
                    $parameter->writtenType,
                    null,
                    null,
                    true,
                );
            }
        }

        return $properties;
    }

    /**
     * The hooks a property declares (`{ get => …; set { … } }`), by name in order: `get`, `set`.
     *
     * @return list<string>
     */
    private function hooks(): array
    {
        $found = [];
        $depth = 0;
        $expectsHook = true;
        foreach ($this->group() as $token) {
            if (self::opens($token)) {
                $depth++;
                continue;
            } elseif (self::closes($token)) {
                $depth = max(0, $depth - 1);
                $expectsHook = $depth === 0;
                continue;
            } elseif ($depth > 0) {
                continue;
            }
            if ($token->is(';')) {
                $expectsHook = true;
            } elseif ($expectsHook && ($token->is('get') || $token->is('set'))) {
                $found[] = strtolower($token->text);
                $expectsHook = false;
            } elseif (!($token->is('final') || $token->is('&'))) {
                $expectsHook = false;
            }
        }

        return $found;
    }

    private function memberModifiers(): Modifiers
    {
        $modifiers = new Modifiers();
        while (true) {
            $visibility = Visibility::named($this->peek(0));
            if ($visibility !== null) {
                if (($this->peek(1)?->is('(') ?? false) && ($this->peek(2)?->is('set') ?? false) && ($this->peek(3)?->is(')') ?? false)) {
                    $modifiers->set = $visibility;
                    $this->i += 4;
                    continue;
                }
                $modifiers->visibility = $visibility;
            } elseif ($this->at('static')) {
                $modifiers->static = true;
            } elseif ($this->at('abstract')) {
                $modifiers->abstract = true;
            } elseif ($this->at('final')) {
                $modifiers->final = true;
            } elseif ($this->at('readonly')) {
                $modifiers->readonly = true;
            } elseif ($this->at('var')) {
                $modifiers->visibility = Visibility::Public;
            } else {
                return $modifiers;
            }
            $this->i++;
        }
    }

    /** A function's or method's parameters and return type, from its `(`. */
    private function callable(bool $byReference): CallableSignature
    {
        $parameters = [];
        foreach (self::split($this->group()) as $part) {
            if ($part !== []) {
                $parameters[] = self::parameter($part);
            }
        }
        $returns = $this->eat(':') ? Printer::type($this->until(['{', ';', '=>'])) : null;

        return new CallableSignature($byReference, $parameters, $returns);
    }

    /**
     * One parameter's tokens: attributes, promotion modifiers, type, `&`, `...`, the variable and its default.
     *
     * @param list<Token> $tokens
     */
    private static function parameter(array $tokens): Parameter
    {
        $parser = new self($tokens);
        $attributes = $parser->attributes();
        $modifiers = $parser->memberModifiers();
        $promotion = $modifiers->visibility !== null || $modifiers->readonly || $modifiers->set !== null ? $modifiers : null;
        $typeStart = $parser->i;
        while (($token = $parser->peek(0)) !== null) {
            $next = $parser->peek(1);
            $reference = $token->is('&') && $next !== null && ($next->kind === TokenKind::Variable || $next->is('...'));
            if ($token->kind === TokenKind::Variable || $token->is('...') || $reference) {
                break;
            }
            $parser->i++;
        }
        $writtenType = array_slice($tokens, $typeStart, $parser->i - $typeStart);
        $byReference = $parser->eat('&');
        $variadic = $parser->eat('...');
        $variable = $parser->peek(0);
        if ($variable === null || $variable->kind !== TokenKind::Variable) {
            throw new ParseException($tokens[0]->line, 'a parameter has no name');
        }
        $parser->i++;
        $default = $parser->eat('=') ? Printer::expression(array_slice($tokens, $parser->i)) : null;
        $doc = null;
        for ($index = count($tokens) - 1; $index >= 0 && $doc === null; $index--) {
            $doc = $tokens[$index]->doc;
        }

        return new Parameter(
            $variable->text,
            $variable->line,
            $writtenType === [] ? null : Printer::type($writtenType),
            $default,
            $byReference,
            $variadic,
            $attributes,
            $promotion,
            Doc::read($doc),
        );
    }
}
