"""Expressions, read from a logical line's tokens."""

from __future__ import annotations

from typing import Optional

from ._expr import (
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
    Name,
    NameTarget,
    NoneValue,
    Number,
    Opaque,
    OpaqueCondition,
    quoted,
    Set,
    Starred,
    Str,
    Sum,
    Tuple,
    Unpack,
)
from ._lex import ReadError, Token

# The brackets that open and close a group.
_OPENING = ("(", "[", "{")
_CLOSING = (")", "]", "}")



class Parser:
    """Expressions, read from a logical line's tokens."""

    def __init__(self, tokens: list[Token], source: str, path: str) -> None:
        self.tokens = tokens
        self.position = 0
        self.source = source
        self.path = path

    def peek(self, offset: int = 0) -> Optional[Token]:
        index = self.position + offset
        return self.tokens[index] if index < len(self.tokens) else None

    def peek_op(self, op: str) -> bool:
        token = self.peek()
        return token is not None and token.kind == "op" and token.text == op

    def peek_name(self, name: str) -> bool:
        token = self.peek()
        return token is not None and token.kind == "name" and token.text == name

    def line(self) -> int:
        token = self.peek() or (self.tokens[-1] if self.tokens else None)
        return token.line if token is not None else 0

    def fail(self, what: str, line: Optional[int] = None) -> ReadError:
        return ReadError(f"{self.path}:{self.line() if line is None else line}: {what}")

    def expect(self, op: str) -> None:
        if not self.peek_op(op):
            token = self.peek()
            found = "the end of the line" if token is None else quoted(token.text)
            raise self.fail(f"expected {op}, found {found}")
        self.position += 1

    def text(self, start: int) -> str:
        """The source text from token `start` up to the current position, its whitespace collapsed."""
        end = max(self.position - 1, 0)
        if start >= len(self.tokens) or end >= len(self.tokens):
            return ""
        return " ".join(self.source[self.tokens[start].start : self.tokens[end].end].split())

    def skip_expression(self) -> None:
        """Skips to the end of the current expression: a comma, colon or closing bracket at this depth, or the end of the
        line."""
        depth = 0
        while (token := self.peek()) is not None:
            if token.kind == "op":
                if token.text in _OPENING:
                    depth += 1
                elif token.text in _CLOSING:
                    if depth == 0:
                        return
                    depth -= 1
                elif token.text in (",", ":") and depth == 0:
                    return
            # A lambda's parameters end at its colon, which is part of it.
            if token.kind == "name" and token.text == "lambda" and depth == 0:
                while self.peek() is not None and not self.peek_op(":"):
                    self.position += 1
            self.position += 1

    def expression(self) -> Expr:
        start = self.position
        if self.peek_name("lambda"):
            self.skip_expression()
            return Opaque(self.text(start))
        first = self.unary()
        if self.at_expression_end():
            return first
        # `a + b + …`: its operands, as an operations list may be concatenated.
        if self.peek_op("+"):
            operands = [first]
            while self.peek_op("+"):
                self.position += 1
                try:
                    operands.append(self.unary())
                except ReadError:
                    break
            if self.at_expression_end() and len(operands) > 1:
                return Sum(operands, self.text(start))
            self.position = start
        # An operator, a conditional or a comparison: the whole expression is kept as written.
        self.skip_expression()
        return Opaque(self.text(start))

    def at_expression_end(self) -> bool:
        token = self.peek()
        if token is None:
            return True
        return (token.kind == "op" and token.text in (",", ")", "]", "}", ":", "=")) or (
            token.kind == "name" and token.text == "for"
        )

    def unary(self) -> Expr:
        following = self.peek(1)
        if self.peek_op("-") and following is not None and following.kind == "number":
            start = self.position
            self.position += 2
            return self.trailers(Number(f"-{following.text}"), start)
        start = self.position
        return self.trailers(self.atom(), start)

    def trailers(self, expr: Expr, start: int) -> Expr:
        """`expr`, which starts at token `start`, with the attributes, calls and subscripts after it."""
        while True:
            if self.peek_op("."):
                self.position += 1
                token = self.peek()
                if token is None or token.kind != "name":
                    raise self.fail("expected a name after .")
                expr = Attribute(expr, token.text)
                self.position += 1
            elif self.peek_op("("):
                line = self.line()
                opening = self.position
                self.position += 1
                arguments = self.arguments()
                if arguments is not None:
                    expr = Call(expr, arguments[0], arguments[1], line)
                else:
                    # A generator or starred argument: the call is kept as written.
                    self.position = opening
                    self.skip_balanced()
                    expr = Opaque(self.text(start))
            elif self.peek_op("["):
                self.skip_balanced()
                expr = Opaque(self.text(start))
            else:
                return expr

    def skip_balanced(self) -> None:
        """Skips a bracketed group starting at the current opening bracket."""
        depth = 0
        while (token := self.peek()) is not None:
            if token.kind == "op":
                if token.text in _OPENING:
                    depth += 1
                elif token.text in _CLOSING:
                    depth -= 1
                    if depth == 0:
                        self.position += 1
                        return
            self.position += 1
        raise self.fail("unclosed bracket")

    def arguments(self) -> Optional[tuple[list[Expr], list[tuple[str, Expr]]]]:
        """A call's arguments after its `(`, through its `)`; `None` for a form read as written (`*args`, `**kwargs`, a
        generator)."""
        args: list[Expr] = []
        kwargs: list[tuple[str, Expr]] = []
        while True:
            if self.peek_op(")"):
                self.position += 1
                return args, kwargs
            if self.peek_op("*") or self.peek_op("**"):
                return None
            token, following = self.peek(), self.peek(1)
            keyword = None
            if token is not None and token.kind == "name" and following is not None:
                if following.kind == "op" and following.text == "=":
                    keyword = token.text
                    self.position += 2
            value = self.expression()
            if self.peek_name("for"):
                return None
            if keyword is not None:
                kwargs.append((keyword, value))
            else:
                args.append(value)
            if self.peek_op(","):
                self.position += 1
            elif not self.peek_op(")"):
                raise self.fail("expected , or ) in a call")

    def sequence(self, close: str) -> Optional[tuple[list[Expr], bool] | Expr]:
        """The items of a bracketed sequence after its opening bracket, through `close`, and whether a comma separated
        them, a starred item a `Starred`; a comprehension's element, with the position at its `for`; `None` for a form
        read as written (`**`)."""
        items: list[Expr] = []
        comma = False
        while True:
            if self.peek_op(close):
                self.position += 1
                return items, comma
            if self.peek_op("**"):
                return None
            starred = self.peek_op("*")
            if starred:
                self.position += 1
            item = self.expression()
            if self.peek_name("for"):
                return item if not items and not starred else None
            items.append(Starred(item) if starred else item)
            if self.peek_op(","):
                self.position += 1
                comma = True
            elif not self.peek_op(close):
                raise self.fail(f"expected , or {close}")

    def atom(self) -> Expr:
        token = self.peek()
        if token is None:
            raise self.fail("expected an expression")
        start = self.position
        if token.kind == "name":
            self.position += 1
            return self.word(token, start)
        if token.kind == "number":
            self.position += 1
            return Number(token.text)
        if token.kind == "str":
            # Adjacent literals are one string.
            joined = []
            opaque = False
            while (literal := self.peek()) is not None and literal.kind == "str":
                joined.append(literal.value)
                opaque = opaque or literal.opaque
                self.position += 1
            return Opaque(self.text(start)) if opaque else Str("".join(joined))
        if token.text == "(":
            self.position += 1
            read = self.sequence(")")
            if isinstance(read, tuple):
                items, comma = read
                if len(items) == 1 and not comma and not isinstance(items[0], Starred):
                    return items[0]
                return Tuple(items)
            return self.opaque_group(start)
        if token.text == "[":
            self.position += 1
            read = self.sequence("]")
            if isinstance(read, tuple):
                return List(read[0])
            if read is not None:
                clauses = self.clauses("]")
                if clauses is not None:
                    return Comprehension(read, clauses, self.text(start))
            return self.opaque_group(start)
        if token.text == "{":
            self.position += 1
            return self.braces(start)
        self.skip_expression()
        if self.position == start:
            raise self.fail(f"unexpected {quoted(token.text)}", token.line)
        return Opaque(self.text(start))

    def word(self, token: Token, start: int) -> Expr:
        """A name, or the keyword `token` is, after it."""
        if token.text == "True":
            return Bool(True)
        if token.text == "False":
            return Bool(False)
        if token.text == "None":
            return NoneValue()
        if token.text in ("not", "await", "yield"):
            self.position = start
            self.skip_expression()
            return Opaque(self.text(start))
        return Name(token.text)

    def opaque_group(self, start: int) -> Expr:
        self.position = start
        self.skip_balanced()
        return Opaque(self.text(start))

    def braces(self, start: int) -> Expr:
        """A dict or set after its `{`."""
        if self.peek_op("}"):
            self.position += 1
            return Dict([])
        if self.peek_op("**") or self.peek_op("*"):
            return self.opaque_group(start)
        first = self.expression()
        if not self.peek_op(":"):
            self.position = start + 1
            read = self.sequence("}")
            if isinstance(read, tuple) and not any(isinstance(item, Starred) for item in read[0]):
                return Set(read[0])
            return self.opaque_group(start)
        pairs: list[tuple[Expr, Expr]] = []
        key = first
        while True:
            self.expect(":")
            value = self.expression()
            if self.peek_name("for"):
                return self.opaque_group(start)
            pairs.append((key, value))
            if self.peek_op(","):
                self.position += 1
            if self.peek_op("}"):
                self.position += 1
                return Dict(pairs)
            if self.peek_op("**"):
                return self.opaque_group(start)
            key = self.expression()

    def clauses(self, close: str) -> Optional[list[For | If]]:
        """A comprehension's clauses from its first `for`, through `close`; `None` for one read as written (`async for`,
        a target other than names)."""
        clauses: list[For | If] = []
        while True:
            if self.peek_op(close):
                self.position += 1
                return clauses
            if self.peek_name("for"):
                self.position += 1
                target = self.target()
                if target is None or not self.peek_name("in"):
                    return None
                self.position += 1
                clauses.append(For(target, self.clause_part(close)))
            elif self.peek_name("if"):
                self.position += 1
                clauses.append(If(self.condition(close)))
            else:
                return None

    def target(self) -> Optional[NameTarget | Unpack]:
        """What a `for` binds: `name` (or `(name)`), or the names it unpacks each item into (`a, b`, `(a, b)`, `(a,)`);
        `None` for another target."""
        bracketed = self.peek_op("(")
        if bracketed:
            self.position += 1
        names: list[str] = []
        comma = False
        while (token := self.peek()) is not None and token.kind == "name":
            if token.text == "in":
                break
            names.append(token.text)
            self.position += 1
            if not self.peek_op(","):
                break
            self.position += 1
            comma = True
        if bracketed:
            if not self.peek_op(")"):
                return None
            self.position += 1
        if not names:
            return None
        if len(names) == 1 and not comma:
            return NameTarget(names[0])
        return Unpack(names)

    def at_clause_end(self, close: str) -> bool:
        """Whether the position is at the end of a comprehension's clause: its next `for` or `if`, or its closing
        bracket."""
        return self.peek_name("for") or self.peek_name("if") or self.peek_op(close)

    def skip_clause(self, close: str) -> None:
        """Skips to the end of a comprehension's clause."""
        depth = 0
        while (token := self.peek()) is not None:
            if depth == 0 and self.at_clause_end(close):
                return
            if token.kind == "op":
                if token.text in _OPENING:
                    depth += 1
                elif token.text in _CLOSING:
                    if depth == 0:
                        return
                    depth -= 1
            self.position += 1

    def clause_part(self, close: str) -> Expr:
        """A clause's value through the clause's end: one expression, else its source text."""
        start = self.position
        try:
            value = self.unary()
            if self.at_clause_end(close):
                return value
        except ReadError:
            pass
        self.position = start
        self.skip_clause(close)
        return Opaque(self.text(start))

    def condition(self, close: str) -> Compare | OpaqueCondition:
        """An `if` clause's condition: a comparison of two expressions, else its source text."""
        start = self.position
        try:
            left = self.unary()
            comparison = self.comparison()
            if comparison is not None:
                right = self.unary()
                if self.at_clause_end(close):
                    return Compare(left, comparison, right)
        except ReadError:
            pass
        self.position = start
        self.skip_clause(close)
        return OpaqueCondition(self.text(start))

    def comparison(self) -> Optional[Comparison]:
        """The comparison at the position, which it moves past: `==`, `!=`, `in` or `not in`."""
        following = self.peek(1)
        if self.peek_op("=="):
            comparison, width = Comparison.EQUAL, 1
        elif self.peek_op("!="):
            comparison, width = Comparison.NOT_EQUAL, 1
        elif self.peek_name("in"):
            comparison, width = Comparison.IN, 1
        elif self.peek_name("not") and following is not None and following.kind == "name" and following.text == "in":
            comparison, width = Comparison.NOT_IN, 2
        else:
            return None
        self.position += width
        return comparison


