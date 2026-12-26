"""The expressions a migration's Python is read into, the module it reads, and an expression written back as Python
(`render`)."""

from __future__ import annotations

import enum
import re
import unicodedata
from dataclasses import dataclass, field
from typing import Optional

from .constants import JSON_INTEGER_BITS

# An integer as Python writes one without a base: an optional sign and decimal digits.
_DECIMAL = re.compile(r"[+-]?[0-9]+")



def bounded_int(text: str, bits: int) -> Optional[int]:
    """The decimal integer `text` (an optional sign, then digits) when it fits a signed integer of `bits` bits, else
    `None`: one with more digits than any that fits is refused before it is converted, so Python's limit on converting
    long decimal text never applies."""
    sign = -1 if text.startswith("-") else 1
    digits = text.lstrip("+-").lstrip("0") or "0"
    if len(digits) > len(str(1 << bits)):
        return None
    value = sign * int(digits)
    return value if -(1 << (bits - 1)) <= value < (1 << (bits - 1)) else None


class Expr:
    """A Python expression, as far as a migration needs one read."""

    def as_str(self) -> Optional[str]:
        """The text of a string literal; `None` for anything else."""
        return None

    def as_bool(self) -> Optional[bool]:
        """The value of `True` or `False`; `None` for anything else."""
        return None

    def as_int(self) -> Optional[int]:
        """The value of a decimal integer literal that fits in 64 bits; `None` for anything else."""
        return None

    def items(self) -> Optional[list[Expr]]:
        """The items of a list, tuple or set; `None` for anything else, or one a starred item unpacks into."""
        return None

    def is_none(self) -> bool:
        """Whether it is `None`."""
        return False


@dataclass
class Str(Expr):
    """A string literal, adjacent ones joined: its text, decoded."""

    value: str

    def as_str(self) -> Optional[str]:
        return self.value


@dataclass
class Number(Expr):
    """A number, as written (`-12`, `0x10`, `1_000`, `1e-3`)."""

    text: str

    def as_int(self) -> Optional[int]:
        plain = self.text.replace("_", "")
        return bounded_int(plain, JSON_INTEGER_BITS) if _DECIMAL.fullmatch(plain) else None


@dataclass
class Bool(Expr):
    """`True` or `False`."""

    value: bool

    def as_bool(self) -> Optional[bool]:
        return self.value


@dataclass
class NoneValue(Expr):
    """`None`."""

    def is_none(self) -> bool:
        return True


@dataclass
class Name(Expr):
    """A name; once resolved (`resolve`), the dotted path it means outside its module."""

    name: str


@dataclass
class Attribute(Expr):
    """`base.name`."""

    base: Expr
    name: str


@dataclass
class Call(Expr):
    """A call: its function, its positional and keyword arguments, in order, and the line of its `(`."""

    function: Expr
    args: list[Expr] = field(default_factory=list)
    kwargs: list[tuple[str, Expr]] = field(default_factory=list)
    line: int = 0

    def arg(self, position: int, name: str) -> Optional[Expr]:
        """The keyword argument `name`, or else the positional argument at `position`."""
        keyword = self.kwarg(name)
        if keyword is not None:
            return keyword
        return self.args[position] if position < len(self.args) else None

    def kwarg(self, name: str) -> Optional[Expr]:
        """The keyword argument `name`, its first when it is given twice."""
        return next((value for key, value in self.kwargs if key == name), None)


class _Sequence(Expr):
    elements: list[Expr]

    def items(self) -> Optional[list[Expr]]:
        if any(isinstance(item, Starred) for item in self.elements):
            return None
        return self.elements


@dataclass
class List(_Sequence):
    """`[a, b]`."""

    elements: list[Expr]


@dataclass
class Tuple(_Sequence):
    """`(a, b)`, or `a, b` in an assignment."""

    elements: list[Expr]


@dataclass
class Set(_Sequence):
    """`{a, b}`."""

    elements: list[Expr]


@dataclass
class Dict(Expr):
    """`{key: value}`: its pairs, in order."""

    pairs: list[tuple[Expr, Expr]]


@dataclass
class Sum(Expr):
    """`a + b + …`: its operands, and its source text."""

    operands: list[Expr]
    text: str


@dataclass
class Starred(Expr):
    """`*items` in a list or tuple, which unpacks into it."""

    item: Expr


@dataclass
class Opaque(Expr):
    """Anything else, as its source text, whitespace collapsed."""

    text: str


@dataclass
class NameTarget:
    """`for name in …`: the item."""

    name: str

    @property
    def names(self) -> list[str]:
        return [self.name]


@dataclass
class Unpack:
    """`for a, b in …` or `for (a,) in …`: the item's parts, one name each."""

    names: list[str]


#: What a comprehension's `for` binds each item to.
Target = "NameTarget | Unpack"


class Comparison(enum.Enum):
    """A comparison a comprehension's condition makes."""

    EQUAL = "=="
    NOT_EQUAL = "!="
    IN = "in"
    NOT_IN = "not in"


@dataclass
class Compare:
    """`left == right`, `!=`, `in` or `not in`."""

    left: Expr
    comparison: Comparison
    right: Expr


@dataclass
class OpaqueCondition:
    """Any other condition, as its source text."""

    text: str


#: An `if` clause's condition.
Condition = "Compare | OpaqueCondition"


@dataclass
class For:
    """`for target in iterable`."""

    target: NameTarget | Unpack
    iterable: Expr


@dataclass
class If:
    """`if condition`."""

    condition: Compare | OpaqueCondition


#: A comprehension's clause.
Clause = "For | If"


@dataclass
class Comprehension(Expr):
    """`[element for name in iterable if condition …]`: its element, its clauses and its source text."""

    element: Expr
    clauses: list[For | If]
    text: str


@dataclass
class Function:
    """A top-level function: its name, its line, and the call it returns when it takes no parameters, has no decorator
    and its whole body (a docstring aside) is one `return` of a readable call, as Django's generated helpers
    (`def _uuid_id(): return models.UUIDField(…)`) are; otherwise `None`."""

    name: str
    line: int
    returns: Optional[Expr] = None


@dataclass
class Class:
    """A top-level class: its name, its line and its body's `name = value` assignments, in order, with their lines."""

    name: str
    line: int
    assignments: list[tuple[str, Expr, int]] = field(default_factory=list)

    def get(self, name: str) -> Optional[Expr]:
        """The value the body's last assignment to `name` gives it."""
        return next((value for key, value, _ in reversed(self.assignments) if key == name), None)


@dataclass
class Module:
    """A module: what its imports bind, its top-level assignments and its classes' assignments."""

    #: Each name an import binds, and the dotted path it binds it to.
    imports: dict[str, str] = field(default_factory=dict)
    #: The module's own `name = value` statements at its top level, in order, with their lines; those it couldn't read
    #: are left out.
    assignments: list[tuple[str, Expr, int]] = field(default_factory=list)
    #: The names other statements may rebind or change (`OPS += …`, `OPS.append(…)`, an assignment in an `if` block),
    #: with their lines.
    changes: list[tuple[str, int]] = field(default_factory=list)
    classes: list[Class] = field(default_factory=list)
    #: The module's top-level `def` statements, decorated or not, in order.
    functions: list[Function] = field(default_factory=list)

    def value(self, name: str, line: int) -> Optional[tuple[Expr, int]]:
        """The value the top-level assignment to `name` last gave it before `line`, and that assignment's line."""
        return next(((value, at) for key, value, at in reversed(self.assignments) if key == name and at < line), None)

    def changed(self, name: str, after: int, before: int) -> Optional[int]:
        """The line of a statement that may change `name` after line `after` and before line `before`."""
        return next((at for key, at in self.changes if key == name and after < at < before), None)

    def dotted(self, expr: Expr) -> Optional[str]:
        """The dotted path a name or attribute path refers to: its first name through the module's imports."""
        if isinstance(expr, Name):
            return self.imports.get(expr.name, expr.name)
        if isinstance(expr, Attribute):
            base = self.dotted(expr.base)
            return None if base is None else f"{base}.{expr.name}"
        return None

    def helpers(self) -> dict[str, Function]:
        """The helpers a call may inline, by name: each function the module defines once, that returns a call, and whose
        name nothing else binds or changes. A call uses one only after its line."""
        defined: dict[str, list[Function]] = {}
        for function in self.functions:
            defined.setdefault(function.name, []).append(function)
        rebound = {
            *self.imports,
            *(key for key, _, _ in self.assignments),
            *(key for key, _ in self.changes),
            *(cls.name for cls in self.classes),
        }
        return {
            name: functions[0]
            for name, functions in sorted(defined.items())
            if len(functions) == 1 and functions[0].returns is not None and name not in rebound
        }


def render(expr: Expr) -> str:
    """An expression as Python source, for one shown as written: a string as Rust's debug format writes it, as the Rust
    built-in showed one."""
    if isinstance(expr, Str):
        return quoted(expr.value)
    if isinstance(expr, Number):
        return expr.text
    if isinstance(expr, Bool):
        return "True" if expr.value else "False"
    if isinstance(expr, NoneValue):
        return "None"
    if isinstance(expr, Name):
        return expr.name
    if isinstance(expr, Attribute):
        return f"{render(expr.base)}.{expr.name}"
    if isinstance(expr, Call):
        parts = [render(arg) for arg in expr.args] + [f"{key}={render(value)}" for key, value in expr.kwargs]
        return f"{render(expr.function)}({', '.join(parts)})"
    if isinstance(expr, List):
        return f"[{_joined(expr.elements)}]"
    if isinstance(expr, Tuple) and len(expr.elements) == 1:
        return f"({_joined(expr.elements)},)"
    if isinstance(expr, Tuple):
        return f"({_joined(expr.elements)})"
    if isinstance(expr, Set):
        return f"{{{_joined(expr.elements)}}}"
    if isinstance(expr, Dict):
        return "{" + ", ".join(f"{render(key)}: {render(value)}" for key, value in expr.pairs) + "}"
    if isinstance(expr, Starred):
        return f"*{render(expr.item)}"
    if isinstance(expr, (Sum, Opaque, Comprehension)):
        return expr.text
    raise TypeError(f"Not an expression: {expr!r}")


def _joined(items: list[Expr]) -> str:
    return ", ".join(render(item) for item in items)


# The escapes Rust's debug format writes for these characters.
_DEBUG_ESCAPES = {"\0": "\\0", "\t": "\\t", "\r": "\\r", "\n": "\\n", "\\": "\\\\", '"': '\\"'}


def quoted(text: str) -> str:
    """`text` quoted as Rust's debug format writes a string: `"` and `\\` escaped, control and other unprintable
    characters and combining marks as `\\u{…}`."""
    escaped = []
    for c in text:
        if c in _DEBUG_ESCAPES:
            escaped.append(_DEBUG_ESCAPES[c])
        elif not c.isprintable() or unicodedata.category(c) in ("Mn", "Me"):
            escaped.append(f"\\u{{{ord(c):x}}}")
        else:
            escaped.append(c)
    return '"' + "".join(escaped) + '"'
