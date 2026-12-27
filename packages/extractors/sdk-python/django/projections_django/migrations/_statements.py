"""A module's statements: its imports, top-level assignments, classes and functions, read from its logical lines."""

from __future__ import annotations

from typing import Optional

from ._expr import (
    Call,
    Class,
    Expr,
    Function,
    Module,
    Tuple,
)
from ._lex import Line, ReadError, Token, tokenize
from ._parser import Parser

# The brackets that open and close a group.
_OPENING = ("(", "[", "{")
_CLOSING = (")", "]", "}")

# The statements that start a block, which may rebind or change any name its statements do.
_BLOCKS = ("if", "elif", "else", "for", "while", "try", "except", "finally", "with", "match")

# The comparisons that aren't assignments, though they end with `=`.
_COMPARISONS = ("==", "<=", ">=", "!=")


def parse(source: str, path: str, package: str) -> Module:
    """Reads `source` (at `path`, in the package `package`, against which relative imports resolve): its imports, its
    top-level assignments and its top-level classes with the assignments in their bodies, and its top-level functions
    with what the simplest of them return. Other statements are passed over unread. `ReadError` for Python it can't
    read."""
    lines = tokenize(source, path)
    module = Module()
    index = 0
    decorated = False
    while index < len(lines):
        line = lines[index]
        index += 1
        if line.indent != 0:
            continue
        first = line.tokens[0]
        decorator = first.kind == "op" and first.text == "@"
        after_decorator, decorated = decorated, decorator
        keyword = first.text if first.kind == "name" else None
        if keyword in ("class", "def") or keyword in _BLOCKS:
            body_start = index
            while index < len(lines) and lines[index].indent > 0:
                index += 1
            body = lines[body_start:index]
        if keyword == "import":
            _imports(line.tokens[1:], module.imports)
        elif keyword == "from":
            _from_imports(line.tokens[1:], package, module.imports)
        elif keyword == "class":
            module.classes.append(_class(line, body, source, path))
        elif keyword == "def":
            function = _function(line, None if after_decorator else body, source, path)
            if function is not None:
                module.functions.append(function)
        elif keyword in _BLOCKS:
            # A block may rebind or change any name its statements do.
            for statement in [line, *body]:
                module.changes.extend(_touched(statement))
        elif keyword is not None and keyword != "async":
            # A module-level value a class may name; one that can't be read only changes what it names.
            try:
                assignment = _assignment(line, source, path)
            except ReadError:
                assignment = None
            if assignment is not None:
                module.assignments.append(assignment)
            else:
                module.changes.extend(_touched(line))
    return module


def _assignment(line: Line, source: str, path: str) -> Optional[tuple[str, Expr, int]]:
    """A `name = value` statement's name, value and line; `None` for another statement."""
    tokens = line.tokens
    if len(tokens) < 2:
        return None
    target, equals = tokens[0], tokens[1]
    if target.kind != "name" or equals.kind != "op" or equals.text != "=":
        return None
    parser = Parser(tokens[2:], source, path)
    value = parser.expression()
    if parser.position < len(parser.tokens):
        # `a = b, c`: a tuple without brackets.
        items = [value]
        while parser.peek_op(","):
            parser.position += 1
            if parser.peek() is None:
                break
            items.append(parser.expression())
        if parser.position < len(parser.tokens):
            raise ReadError(f"{path}:{target.line}: can't read the assignment to {target.text}")
        return target.text, Tuple(items), target.line
    return target.text, value, target.line


def _class(header: Line, body: list[Line], source: str, path: str) -> Class:
    tokens = header.tokens
    name = tokens[1].text if len(tokens) > 1 else ""
    cls = Class(name, tokens[0].line)
    # The class body's own statements, at its first line's indentation; a method's body is deeper.
    indent = body[0].indent if body else 0
    for line in body:
        if line.indent == indent:
            assignment = _assignment(line, source, path)
            if assignment is not None:
                cls.assignments.append(assignment)
    return cls


def _function(header: Line, body: Optional[list[Line]], source: str, path: str) -> Optional[Function]:
    """The function a `def` line declares, with what it returns when its body (`None` for a decorated function) is that
    simple."""
    tokens = header.tokens
    if len(tokens) < 2 or tokens[1].kind != "name":
        return None
    returns = None if body is None else _returned(header, body, source, path)
    return Function(tokens[1].text, tokens[0].line, returns)


def _returned(header: Line, body: list[Line], source: str, path: str) -> Optional[Expr]:
    """The call a function returns, when it takes no parameters and its whole body (a docstring aside) is one `return`
    of a call the parser reads."""
    tokens = header.tokens

    def op(index: int, text: str) -> bool:
        return index < len(tokens) and tokens[index].kind == "op" and tokens[index].text == text

    if not (op(2, "(") and op(3, ")")):
        return None
    # The colon that ends the header, after any return annotation.
    depth = 0
    colon = None
    for index in range(4, len(tokens)):
        token = tokens[index]
        if token.kind != "op":
            continue
        if token.text in _OPENING:
            depth += 1
        elif token.text in _CLOSING:
            depth = max(depth - 1, 0)
        elif token.text == ":" and depth == 0:
            colon = index
            break
    if colon is None:
        return None
    inline = tokens[colon + 1 :]
    statements = [inline] if inline else [line.tokens for line in body]
    if len(statements) == 1:
        statement = statements[0]
    elif len(statements) == 2 and len(statements[0]) == 1 and statements[0][0].kind == "str":
        statement = statements[1]
    else:
        return None
    keyword, value = statement[0], statement[1:]
    if keyword.kind != "name" or keyword.text != "return" or not value:
        return None
    parser = Parser(value, source, path)
    # Only a call inlines as a field or operation; anything else (a name, an expression kept as its text) leaves the
    # helper's call to stand as it is.
    try:
        returned = parser.expression()
    except ReadError:
        return None
    return returned if isinstance(returned, Call) and parser.position == len(value) else None


def _dotted_name(tokens: list[Token]) -> tuple[str, int]:
    name = ""
    used = 0
    for token in tokens:
        if token.kind == "name" and token.text not in ("as", "import") and (not name or name.endswith(".")):
            name += token.text
        elif token.kind == "op" and token.text in (".", "..."):
            name += token.text
        else:
            break
        used += 1
    return name, used


def _imports(tokens: list[Token], bound: dict[str, str]) -> None:
    parts: list[list[Token]] = [[]]
    for token in tokens:
        if token.kind == "op" and token.text == ",":
            parts.append([])
        else:
            parts[-1].append(token)
    for part in parts:
        name, used = _dotted_name(part)
        if not name:
            continue
        rest = part[used:]
        if len(rest) >= 2 and rest[0].text == "as":
            bound[rest[1].text] = name
        else:
            first = name.split(".")[0]
            bound[first] = first


def _from_imports(tokens: list[Token], package: str, bound: dict[str, str]) -> None:
    module, used = _dotted_name(tokens)
    dots = len(module) - len(module.lstrip("."))
    if dots > 0:
        parts = [part for part in package.split(".") if part]
        for _ in range(1, dots):
            if parts:
                parts.pop()
        rest = module[dots:]
        if rest:
            parts.append(rest)
        module = ".".join(parts)
    if used + 1 > len(tokens):
        return
    names = [token for token in tokens[used + 1 :] if not (token.kind == "op" and token.text in ("(", ")", ","))]
    i = 0
    while i < len(names):
        token = names[i]
        if token.kind == "name":
            target = f"{module}.{token.text}" if module else token.text
            if i + 2 < len(names) and names[i + 1].text == "as":
                bound[names[i + 2].text] = target
                i += 3
                continue
            bound[token.text] = target
        i += 1


def _touched(line: Line) -> list[tuple[str, int]]:
    """The names a statement may rebind or change, with its line: those it assigns to (`a = b = …`, `a += …`,
    `a[0] = …`), deletes, loops over, defines (`def`, `class`), imports or binds with `as`, and one whose method it calls
    (`a.append(…)`)."""
    tokens = line.tokens
    at = tokens[0].line

    def names(selected: list[Token]) -> list[tuple[str, int]]:
        return [(token.text, at) for token in selected if token.kind == "name" and token.text != "as"]

    def position(word: str) -> int:
        return next((index for index, t in enumerate(tokens) if t.kind == "name" and t.text == word), len(tokens))

    first = tokens[0].text
    if first == "del":
        return names(tokens[1:])
    if first in ("def", "class"):
        return names(tokens[1:2])
    if first in ("import", "from"):
        # Every name after `import`: more than it binds (`import a.b` binds only `a`), never less.
        return names(tokens[min(position("import") + 1, len(tokens)) :])
    if first in ("for", "async"):
        return names(tokens[: position("in")])
    # The targets before the last assignment at the statement's own depth.
    depth = 0
    last = None
    for index, token in enumerate(tokens):
        if token.kind != "op":
            continue
        if token.text in _OPENING:
            depth += 1
        elif token.text in _CLOSING:
            depth = max(depth - 1, 0)
        elif token.text not in _COMPARISONS and depth == 0 and token.text.endswith("="):
            last = index
    touched = [] if last is None else names(tokens[:last])
    if tokens[0].kind == "name" and len(tokens) > 1 and tokens[1].kind == "op" and tokens[1].text == ".":
        touched.append((tokens[0].text, at))
    # `with … as name:` and `except … as name:`.
    for before, after in zip(tokens, tokens[1:]):
        if before.kind == "name" and before.text == "as" and after.kind == "name":
            touched.append((after.text, at))
    return touched


