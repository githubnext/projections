<?php

declare(strict_types=1);

namespace GitHubNext\Projections\Laravel\Php;

use GitHubNext\Projections\Laravel\Unicode;

/**
 * What expressions are read in: the file's names, the variables bound to literals, and the file's directory.
 *
 * `literal` evaluates the expressions route files and migrations write as data: strings (interpolating the variables
 * it knows), numbers, `true`, `false` and `null`, arrays, `Foo::class`, `__DIR__`, `.` concatenation and a negated
 * number. Anything else (a call, a constant, an unknown variable) has no literal value, and the caller says so rather
 * than guessing.
 */
final readonly class Scope
{
    /**
     * @param array<string, Literal> $variables the variables bound to literals, by name
     * @param string $directory the repository-relative directory of the file, which `__DIR__` is
     */
    public function __construct(public Names $names, public array $variables, public string $directory) {}

    /** The literal value of `expr`, if it is written as one. */
    public function literal(Expr $expr): ?Literal
    {
        switch ($expr->kind) {
            case ExprKind::String:
                if (!$expr->interpolated) {
                    return Literal::string((string) $expr->value);
                }
                $value = $this->interpolate((string) $expr->value);

                return $value === null ? null : Literal::string($value);
            case ExprKind::Number:
                return Literal::number(str_replace('_', '', (string) $expr->value));
            case ExprKind::Name:
                return match (strtolower((string) $expr->value)) {
                    'true' => Literal::bool(true),
                    'false' => Literal::bool(false),
                    'null' => Literal::null(),
                    '__dir__' => Literal::string($this->directory),
                    default => null,
                };
            case ExprKind::Variable:
                return $this->variables[(string) $expr->value] ?? null;
            case ExprKind::Array:
                return $this->array($expr->items);
            case ExprKind::ClassConstant:
                if (strcasecmp((string) $expr->value, 'class') === 0 && $expr->class?->kind === ExprKind::Name) {
                    return Literal::string($this->names->resolve((string) $expr->class->value));
                }

                return null;
            case ExprKind::Binary:
                if ($expr->op !== '.' || $expr->left === null || $expr->right === null) {
                    return null;
                }
                $left = $this->literal($expr->left)?->toText();
                $right = $left === null ? null : $this->literal($expr->right)?->toText();

                return $left === null || $right === null ? null : Literal::string($left . $right);
            case ExprKind::Unary:
                $operand = $expr->op === '-' && $expr->operand !== null ? $this->literal($expr->operand) : null;

                return $operand?->kind === LiteralKind::Number ? Literal::number("-{$operand->value}") : null;
            default:
                return null;
        }
    }

    /** @param list<Item> $items */
    private function array(array $items): ?Literal
    {
        $literals = [];
        foreach ($items as $item) {
            if ($item->spread) {
                return null;
            }
            $key = null;
            if ($item->key !== null) {
                $key = $this->literal($item->key);
                if ($key === null) {
                    return null;
                }
            }
            $value = $this->literal($item->value);
            if ($value === null) {
                return null;
            }
            $literals[] = [$key, $value];
        }

        return Literal::array($literals);
    }

    /** A class name written as `Foo::class` or as a string, resolved. */
    public function class(Expr $expr): ?string
    {
        if ($expr->kind === ExprKind::ClassConstant && strcasecmp((string) $expr->value, 'class') === 0) {
            return $expr->class?->kind === ExprKind::Name ? $this->names->resolve((string) $expr->class->value) : null;
        } elseif ($expr->kind === ExprKind::String && !$expr->interpolated) {
            return ltrim((string) $expr->value, '\\');
        }

        return null;
    }

    /**
     * A double-quoted string's value with `$name` and `{$name}` replaced by the variables' values; null when it
     * interpolates anything else.
     */
    private function interpolate(string $value): ?string
    {
        $out = '';
        $rest = $value;
        while (($index = strcspn($rest, '${')) < strlen($rest)) {
            $out .= substr($rest, 0, $index);
            $after = substr($rest, $index);
            if (str_starts_with($after, '{$')) {
                $braced = substr($after, 2);
                $end = strpos($braced, '}');
                if ($end === false) {
                    return null;
                }
                $name = substr($braced, 0, $end);
                $length = $end + 3;
            } elseif (str_starts_with($after, '$')) {
                $plain = substr($after, 1);
                $length = self::nameLength($plain);
                if ($length === 0) {
                    $out .= '$';
                    $rest = $plain;
                    continue;
                }
                // `$user->name` and `$items[0]` interpolate more than a variable.
                $following = substr($plain, $length);
                if (str_starts_with($following, '->') || str_starts_with($following, '[')) {
                    return null;
                }
                $name = substr($plain, 0, $length);
                $length++;
            } else {
                $out .= '{';
                $rest = substr($after, 1);
                continue;
            }
            if (self::nameLength($name) !== strlen($name)) {
                return null;
            }
            $text = ($this->variables[$name] ?? null)?->toText();
            if ($text === null) {
                return null;
            }
            $out .= $text;
            $rest = substr($after, $length);
        }

        return $out . $rest;
    }

    /** How many bytes at the start of `text` are letters, numbers and `_`. */
    private static function nameLength(string $text): int
    {
        $length = 0;
        foreach (Unicode::chars($text) as $c) {
            if ($c !== '_' && !Unicode::isAlphanumeric($c)) {
                break;
            }
            $length += strlen($c);
        }

        return $length;
    }
}
