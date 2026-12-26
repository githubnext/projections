"""Python's tokens, grouped into logical lines with their indentation: the part of Python a migration module is written
in, read as text, never compiled, so a migration reads the same whichever Python runs it."""

from __future__ import annotations

import re
from dataclasses import dataclass, field

from .constants import ESCAPE_WIDTHS, OCTAL_ESCAPE_DIGITS, TAB_WIDTH

# The operators longer than one character, and `~`, longest first where one starts another.
_OPERATORS = (
    "**=", "//=", ">>=", "<<=", "...", "->", ":=", "**", "//", "==", "!=", "<=", ">=", "<<", ">>", "+=", "-=", "*=",
    "/=", "%=", "&=", "|=", "^=", "@=", "<>", "~",
)  # fmt: skip

# The prefixes a string literal may have, each at most two of these letters.
_PREFIX_LETTERS = "rRbBuUfFtT"

# The longest prefix a string literal has.
_PREFIX_LENGTH = 2

# The digits an escape's hexadecimal value is written with, after an optional `+`, as an unsigned number is parsed.
_HEX = re.compile(r"\+?[0-9A-Fa-f]+")

# An octal escape's digits.
_OCTAL = "01234567"

# The simple escapes, and what each stands for.
_ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "a": "\x07", "b": "\x08", "f": "\x0c", "v": "\x0b"}

# Code points that are no character: surrogates, and those beyond Unicode.
_SURROGATES = range(0xD800, 0xE000)
_LAST_CODE_POINT = 0x10FFFF


class ReadError(ValueError):
    """Python a migration module is written in that can't be read: `path:line: what`."""


@dataclass
class Token:
    """A token: its kind (`name`, `number`, `str` or `op`), its text as written, its line and where it is in the source.
    A string's `value` is its text, decoded, or as written for one that interpolates or isn't text (`opaque`)."""

    kind: str
    text: str
    line: int
    start: int
    end: int
    value: str = ""
    opaque: bool = False


@dataclass
class Line:
    """A logical line: its indentation and tokens."""

    indent: int
    tokens: list[Token] = field(default_factory=list)


def tokenize(source: str, path: str) -> list[Line]:
    """The logical lines of `source`, at `path`; `ReadError` for an unterminated string or an unbalanced bracket."""
    length = len(source)
    lines: list[Line] = []
    tokens: list[Token] = []
    i, line, depth, indent = 0, 1, 0, 0
    line_start = True

    def at(index: int) -> str | None:
        return source[index] if index < length else None

    while i < length:
        c = source[i]
        if line_start:
            indent, i = _indentation(source, i)
            line_start = False
        elif c == "\n":
            line += 1
            i += 1
            if depth == 0:
                if tokens:
                    lines.append(Line(indent, tokens))
                    tokens = []
                line_start = True
        elif c in "\r \t\x0c\ufeff":
            i += 1
        elif c == "#":
            while i < length and source[i] != "\n":
                i += 1
        elif c == "\\" and (at(i + 1) == "\n" or (at(i + 1) == "\r" and at(i + 2) == "\n")):
            i += 3 if at(i + 1) == "\r" else 2
            line += 1
        elif c.isalpha() or c == "_":
            start = i
            while i < length and (source[i].isalnum() or source[i] == "_"):
                i += 1
            word = source[start:i]
            if at(i) in ("'", '"') and len(word) <= _PREFIX_LENGTH and all(letter in _PREFIX_LETTERS for letter in word):
                token, i, spanned = _string(source, start, i, word, line, path)
                tokens.append(token)
                line += spanned
            else:
                tokens.append(Token("name", word, line, start, i))
        elif c in ("'", '"'):
            token, i, spanned = _string(source, i, i, "", line, path)
            tokens.append(token)
            line += spanned
        elif _ascii_digit(c) or (c == "." and _ascii_digit(at(i + 1))):
            start = i
            i = _number_end(source, i)
            tokens.append(Token("number", source[start:i], line, start, i))
        else:
            text = next((op for op in _OPERATORS if source.startswith(op, i)), c)
            if text in ("(", "[", "{"):
                depth += 1
            elif text in (")", "]", "}"):
                if depth == 0:
                    raise ReadError(f"{path}:{line}: unbalanced {text}")
                depth -= 1
            tokens.append(Token("op", text, line, i, i + len(text)))
            i += len(text)
    if depth != 0:
        raise ReadError(f"{path}:{line}: unclosed bracket at the end of the file")
    if tokens:
        lines.append(Line(indent, tokens))
    return lines


def _indentation(source: str, i: int) -> tuple[int, int]:
    """The width of the indentation of the line starting at `i`, and the index after it."""
    width = 0
    while i < len(source):
        c = source[i]
        if c == " ":
            width += 1
        elif c == "\t":
            width = (width // TAB_WIDTH + 1) * TAB_WIDTH
        elif c == "\x0c":
            width = 0
        else:
            break
        i += 1
    return width, i


def _number_end(source: str, i: int) -> int:
    """The index after the number starting at `i`: its digits, letters, `_`, `.` and an exponent's sign."""
    # Whether an `x` or `X` came before, read once per character rather than again from the number's start.
    hexadecimal = False
    while i < len(source):
        c = source[i]
        exponent_sign = c in "+-" and source[i - 1] in "eE" and not hexadecimal
        if (c.isascii() and c.isalnum()) or c in "_." or exponent_sign:
            hexadecimal = hexadecimal or c in "xX"
            i += 1
        else:
            break
    return i


def _ascii_digit(c: str | None) -> bool:
    return c is not None and "0" <= c <= "9"


def _string(source: str, start: int, quote: int, prefix: str, line: int, path: str) -> tuple[Token, int, int]:
    """The string literal whose prefix starts at `start` and quote at `quote`: its token, the index after it and the
    newlines it spans."""
    length = len(source)

    def at(index: int) -> str | None:
        return source[index] if index < length else None

    q = source[quote]
    triple = at(quote + 1) == q and at(quote + 2) == q
    raw = any(letter in "rR" for letter in prefix)
    # f-strings and t-strings interpolate, and bytes aren't text: both are kept as written.
    opaque = any(letter in "fFtTbB" for letter in prefix)
    i = quote + (3 if triple else 1)
    text: list[str] = []
    spanned = 0
    while True:
        c = at(i)
        if c is None:
            raise ReadError(f"{path}:{line}: unterminated string")
        if c == q and (not triple or (at(i + 1) == q and at(i + 2) == q)):
            i += 3 if triple else 1
            break
        if c == "\n":
            if not triple:
                raise ReadError(f"{path}:{line}: unterminated string")
            spanned += 1
        if c != "\\":
            text.append(c)
            i += 1
            continue
        escaped = at(i + 1)
        if escaped is None:
            raise ReadError(f"{path}:{line}: unterminated string")
        i += 2
        if escaped == "\n":
            spanned += 1
        if raw:
            text.append(c + escaped)
        else:
            i = _escape(source, i, escaped, text)
    written = source[start:i]
    value = written if opaque else "".join(text)
    return Token("str", written, line, start, i, value, opaque), i, spanned


def _escape(source: str, i: int, escaped: str, text: list[str]) -> int:
    """Appends what the escape `\\<escaped>`, whose value's digits start at `i`, stands for to `text`; the index after
    it."""
    if escaped == "\n":
        return i
    if escaped in _ESCAPES:
        text.append(_ESCAPES[escaped])
    elif escaped in "\\'\"":
        text.append(escaped)
    elif escaped in _OCTAL:
        digits = escaped
        while len(digits) < OCTAL_ESCAPE_DIGITS and i < len(source) and source[i] in _OCTAL:
            digits += source[i]
            i += 1
        text.append(chr(int(digits, 8)))
    elif escaped in ESCAPE_WIDTHS:
        width = ESCAPE_WIDTHS[escaped]
        digits = source[i : i + width]
        point = int(digits, 16) if _HEX.fullmatch(digits) else None
        if point is not None and len(digits) == width and point not in _SURROGATES and point <= _LAST_CODE_POINT:
            text.append(chr(point))
            i += width
        else:
            text.append("\\" + escaped)
    else:
        text.append("\\" + escaped)
    return i
