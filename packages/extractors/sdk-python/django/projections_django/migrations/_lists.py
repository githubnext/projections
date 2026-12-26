"""A migration's lists (its `operations` and `dependencies`), as Python builds them from what its module writes: a list or
tuple literal, and the forms built from the module's own literals: a module-level list it names, a concatenation
(`A + B`), a starred item (`*A`, `*[… for …]`) and a list comprehension over literal items, filtered by comparisons with
literals. Nothing is called: anything else (a function's result, a condition on something other than literals) can't be
read statically, and says why."""

from __future__ import annotations

import copy
import math
import re
from dataclasses import dataclass, replace
from typing import Optional, Union

from ._expr import bounded_int
from .constants import EXACT_FLOAT_INTEGER, LIST_BUDGET, LIST_DEPTH, LIST_LIMIT, LITERAL_INTEGER_BITS
from .python import (
    Attribute,
    Bool,
    Call,
    Compare,
    Comparison,
    Comprehension,
    Dict,
    Expr,
    For,
    If,
    List,
    Module,
    Name,
    NameTarget,
    NoneValue,
    Number,
    OpaqueCondition,
    Set,
    Starred,
    Str,
    Sum,
    Tuple,
    render,
)

# The bounds of a 128-bit signed integer, the integers a literal reads as.
_LITERAL_MIN = -(1 << (LITERAL_INTEGER_BITS - 1))
_LITERAL_MAX = (1 << (LITERAL_INTEGER_BITS - 1)) - 1

# Each base prefix, and the digits it takes.
_RADIXES = (("0x", 16, "0123456789abcdef"), ("0o", 8, "01234567"), ("0b", 2, "01"))

# A decimal integer, as an unsigned integer is parsed: an optional `+`, then digits.
_DECIMAL = re.compile(r"\+?[0-9]+")

# A float as Rust parses one: digits with an optional point and exponent, or infinity or NaN.
_FLOAT = re.compile(r"[+-]?(?:(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:e[+-]?[0-9]+)?|inf|infinity|nan)")

# A literal's value, as Python compares it: a str, an int, a float or `None` (`_NONE`).
_NONE = object()


class Unreadable(Exception):
    """Why a list can't be read statically."""


@dataclass(frozen=True)
class _At:
    """Where a name is read: the module's assignments before `line` give its value, and the statements before `until`
    may have changed that value (a list's alias sees what changes the list until the alias is used)."""

    line: int
    until: int


def read(value: Expr, module: Module, line: int) -> list[Expr]:
    """The items `value` lists, in a class defined at `line` of `module` (which sees the module's assignments before
    it); else `Unreadable`, saying why they can't be read."""
    items: list[Expr] = []
    _Reader(module).sequence(value, {}, _At(line, line), 0, items)
    return items


class _Reader:
    def __init__(self, module: Module) -> None:
        self.module = module
        self.steps = 0

    def step(self) -> None:
        self.steps += 1
        if self.steps > LIST_BUDGET:
            raise Unreadable(f"reading it takes more than {LIST_BUDGET} steps")

    def lookup(self, name: str, at: _At) -> Optional[tuple[Expr, _At]]:
        """The value the module's top-level assignment gives `name`, and where what it names is read: through an alias
        (`ALIAS = OPS`), the same list, changed until `at.until`; through anything else, a new value."""
        found = self.module.value(name, at.line)
        if found is None:
            return None
        value, assigned = found
        changed = self.module.changed(name, assigned, at.until)
        if changed is not None:
            raise Unreadable(f"{name} may be changed at line {changed}, after it is assigned")
        until = at.until if isinstance(value, Name) else assigned
        return value, _At(assigned, until)

    def sequence(self, value: Expr, bound: dict[str, Expr], at: _At, depth: int, items: list[Expr]) -> None:
        """Appends the items `value` lists to `items`."""
        self.step()
        if depth > LIST_DEPTH:
            raise Unreadable(f"{render(value)} nests too deeply")
        if isinstance(value, (List, Tuple, Set)):
            for item in value.elements:
                self.step()
                if isinstance(item, Starred):
                    self.sequence(item.item, bound, at, depth + 1, items)
                else:
                    _push(items, substitute(item, bound))
        elif isinstance(value, Sum):
            for operand in value.operands:
                self.sequence(operand, bound, at, depth + 1, items)
        elif isinstance(value, Name):
            if value.name in bound:
                self.sequence(bound[value.name], {}, at, depth + 1, items)
                return
            found = self.lookup(value.name, at)
            if found is None:
                raise Unreadable(f"{value.name} isn't a list the module assigns before using it")
            self.sequence(found[0], {}, found[1], depth + 1, items)
        elif isinstance(value, Comprehension):
            self.comprehension(value, value.clauses, dict(bound), at, depth + 1, items)
        else:
            raise Unreadable(f"{render(value)} isn't a list")

    def comprehension(
        self,
        comprehension: Comprehension,
        clauses: list[For | If],
        bound: dict[str, Expr],
        at: _At,
        depth: int,
        items: list[Expr],
    ) -> None:
        """Appends the comprehension's elements for each binding its `clauses` make."""
        self.step()
        if not clauses:
            _push(items, substitute(comprehension.element, bound))
            return
        clause, rest = clauses[0], clauses[1:]
        if isinstance(clause, If):
            if self.holds(clause.condition, bound, at, depth):
                self.comprehension(comprehension, rest, bound, at, depth, items)
            return
        values: list[Expr] = []
        self.sequence(clause.iterable, bound, at, depth + 1, values)
        for value in values:
            # A name binds only what is known statically: literals, and containers of them.
            if not _fixed(value):
                raise Unreadable(f"{render(value)} isn't a literal")
            inner = dict(bound)
            if isinstance(clause.target, NameTarget):
                inner[clause.target.name] = value
            else:
                names = clause.target.names
                parts = value.items()
                if parts is None or len(parts) != len(names):
                    raise Unreadable(f"{render(value)} doesn't unpack into {', '.join(names)}")
                inner.update(zip(names, parts))
            self.comprehension(comprehension, rest, inner, at, depth, items)

    def holds(self, condition: Compare | OpaqueCondition, bound: dict[str, Expr], at: _At, depth: int) -> bool:
        if isinstance(condition, OpaqueCondition):
            raise Unreadable(f"the condition {condition.text} isn't a comparison with a literal")
        left = self.literal(condition.left, bound, at)
        if condition.comparison in (Comparison.EQUAL, Comparison.NOT_EQUAL):
            right = self.literal(condition.right, bound, at)
            return _equal(left, right) == (condition.comparison == Comparison.EQUAL)
        values: list[Expr] = []
        self.sequence(condition.right, bound, at, depth + 1, values)
        found = False
        for value in values:
            # Each member must be a literal where the list is built.
            if _literal(value) is None:
                raise Unreadable(f"{render(value)} isn't a literal")
            found = _equal(left, value) or found
        return found == (condition.comparison == Comparison.IN)

    def literal(self, expr: Expr, bound: dict[str, Expr], at: _At) -> Expr:
        """A comparison's operand as the literal it is or names."""
        value = expr
        if isinstance(expr, Name):
            if expr.name in bound:
                value = bound[expr.name]
            else:
                found = self.lookup(expr.name, at)
                value = expr if found is None else found[0]
        if _literal(value) is None:
            raise Unreadable(f"{render(expr)} isn't a literal")
        return value


def _push(items: list[Expr], item: Expr) -> None:
    if len(items) >= LIST_LIMIT:
        raise Unreadable(f"it lists more than {LIST_LIMIT} items")
    items.append(item)


def _literal(expr: Expr) -> Optional[Union[str, int, float, object]]:
    """The literal `expr` is, as Python compares it (`True` and `False` are the integers 1 and 0, `None` is `_NONE`);
    `None` for anything else, or a number it can't read exactly (a complex number)."""
    if isinstance(expr, Str):
        return expr.value
    if isinstance(expr, Bool):
        return int(expr.value)
    if isinstance(expr, NoneValue):
        return _NONE
    if not isinstance(expr, Number):
        return None
    plain = expr.text.replace("_", "").lower()
    sign, digits = (-1, plain[1:]) if plain.startswith("-") else (1, plain)
    for prefix, radix, allowed in _RADIXES:
        if digits.startswith(prefix):
            # The digits as a signed integer is parsed, with an optional sign of their own.
            rest = digits[len(prefix) :]
            own = -1 if rest.startswith("-") else 1
            rest = rest[1:] if rest[:1] in ("+", "-") else rest
            if not rest or any(digit not in allowed for digit in rest):
                return None
            # A power of two's base converts in linear time; one longer than any that fits is refused unread.
            if len(rest.lstrip("0")) > LITERAL_INTEGER_BITS:
                return None
            parsed = _bounded(own * int(rest, radix))
            return None if parsed is None else sign * parsed
    if any(mark in digits for mark in (".", "e", "inf", "nan")):
        return float(plain) if _FLOAT.fullmatch(plain) else None
    if digits.endswith("j") or not _DECIMAL.fullmatch(digits):
        return None
    parsed = bounded_int(digits, LITERAL_INTEGER_BITS)
    return None if parsed is None else sign * parsed


def _bounded(value: int) -> Optional[int]:
    return value if _LITERAL_MIN <= value <= _LITERAL_MAX else None


def _fixed(expr: Expr) -> bool:
    """Whether `expr` is known statically: a literal, or a container of them."""
    if isinstance(expr, (List, Tuple, Set)):
        return all(_fixed(item) for item in expr.elements)
    if isinstance(expr, Dict):
        return all(_fixed(key) and _fixed(value) for key, value in expr.pairs)
    return _literal(expr) is not None


def _equal(left: Expr, right: Expr) -> bool:
    """Whether two literals are equal, as Python's `==` says; `Unreadable` where that can't be established exactly."""
    a, b = _literal(left), _literal(right)
    if a is None:
        raise Unreadable(f"{render(left)} can't be compared exactly")
    if b is None:
        raise Unreadable(f"{render(right)} can't be compared exactly")
    kinds = {_kind(a), _kind(b)}
    if kinds == {"int", "float"}:
        integer = a if _kind(a) == "int" else b
        # Integers beyond 2^53 don't convert to a float exactly.
        if abs(integer) > EXACT_FLOAT_INTEGER:
            raise Unreadable(f"{render(left)} and {render(right)} can't be compared exactly")
        return float(a) == float(b)
    if len(kinds) != 1:
        return False
    if _kind(a) == "float" and (math.isnan(a) or math.isnan(b)):
        return False
    return a == b


def _kind(value: object) -> str:
    if value is _NONE:
        return "none"
    if isinstance(value, str):
        return "str"
    if isinstance(value, float):
        return "float"
    return "int"


def substitute(expr: Expr, bound: dict[str, Expr]) -> Expr:
    """`expr` with the names a comprehension binds replaced by their values."""
    if not bound:
        return copy.deepcopy(expr)

    def all_of(items: list[Expr]) -> list[Expr]:
        return [substitute(item, bound) for item in items]

    if isinstance(expr, Name):
        return copy.deepcopy(bound.get(expr.name, expr))
    if isinstance(expr, Attribute):
        return Attribute(substitute(expr.base, bound), expr.name)
    if isinstance(expr, Call):
        kwargs = [(key, substitute(value, bound)) for key, value in expr.kwargs]
        return Call(substitute(expr.function, bound), all_of(expr.args), kwargs, expr.line)
    if isinstance(expr, (List, Tuple, Set)):
        return type(expr)(all_of(expr.elements))
    if isinstance(expr, Dict):
        return Dict([(substitute(key, bound), substitute(value, bound)) for key, value in expr.pairs])
    if isinstance(expr, Starred):
        return Starred(substitute(expr.item, bound))
    if isinstance(expr, Sum):
        return Sum(all_of(expr.operands), expr.text)
    if isinstance(expr, Comprehension):
        # A nested comprehension's own names shadow the outer ones.
        inner = dict(bound)
        for clause in expr.clauses:
            if isinstance(clause, For):
                for name in clause.target.names:
                    inner.pop(name, None)
        return replace(expr, element=substitute(expr.element, inner), clauses=copy.deepcopy(expr.clauses))
    return copy.deepcopy(expr)
