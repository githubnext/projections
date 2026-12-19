"""The runner's scope globs (packages/cli/src/runtime/scope.rs, the `globset` crate with `literal_separator`), ported
so a subject anchor is checked against `repository.declaredScope` as the runner matches it. Like globset, a glob matches
a path's UTF-8 bytes: `?` is one byte, and so is each member of a class. The `scope-globs` conformance cases, generated
by the runner's matcher, hold this port and the other SDKs' to its answers."""

import re

# The characters that make a scope's path a glob rather than a file or directory, as the runner reads them.
_GLOB_CHARACTERS = frozenset("*?[{")
_ANY_BYTE = r"[\x00-\xff]"
_NOT_SEPARATOR = r"[^\x2f]"
_SEPARATOR = r"\x2f"


class _Unparsed(Exception):
    """A glob the runner's matcher doesn't compile, which then matches nothing."""


class _Parser:
    """`glob`'s tokens, as globset parses them: tuples of a kind and its parts."""

    def __init__(self, glob):
        self.characters = list(glob)
        self.index = 0
        self.previous = None
        self.current = None
        self.branches = [[]]
        self.alternates = []

    def bump(self):
        self.previous = self.current
        self.current = self.characters[self.index] if self.index < len(self.characters) else None
        self.index += 1
        return self.current

    def peek(self):
        return self.characters[self.index] if self.index < len(self.characters) else None

    def push(self, token):
        self.branches[-1].append(token)

    def pair(self):
        self.push(("zero-or-more",))
        self.push(("zero-or-more",))

    def star(self):
        before = self.previous
        if self.peek() != "*":
            self.push(("zero-or-more",))
            return
        self.bump()
        if not self.branches[-1]:
            if self.peek() is not None and self.peek() != "/":
                self.pair()
            else:
                self.push(("recursive-prefix",))
                self.bump()
            return
        if before != "/" and (len(self.branches) <= 1 or before not in (",", "{")):
            self.pair()
            return
        following = self.peek()
        if following is None:
            self.bump()
            suffix = True
        elif following in (",", "}") and len(self.branches) >= 2:
            suffix = True
        elif following == "/":
            self.bump()
            suffix = False
        else:
            self.pair()
            return
        popped = self.branches[-1].pop()
        if popped[0] in ("recursive-prefix", "recursive-suffix"):
            self.push(popped)
        else:
            self.push(("recursive-suffix",) if suffix else ("recursive-zero-or-more",))

    def character_class(self):
        ranges = []
        negated = False
        if self.peek() in ("!", "^"):
            self.bump()
            negated = True
        first, in_range = True, False
        while True:
            character = self.bump()
            if character is None:
                raise _Unparsed()
            if character == "]":
                if not first:
                    break
                ranges.append([character, character])
            elif character == "-":
                if first:
                    ranges.append(["-", "-"])
                elif in_range:
                    self.extend(ranges[-1], "-")
                    in_range = False
                else:
                    in_range = True
            else:
                if in_range:
                    self.extend(ranges[-1], character)
                else:
                    ranges.append([character, character])
                in_range = False
            first = False
        if in_range:
            ranges.append(["-", "-"])
        self.push(("class", negated, ranges))

    @staticmethod
    def extend(span, end):
        span[1] = end
        if ord(end) < ord(span[0]):
            raise _Unparsed()

    def parse(self):
        character = self.bump()
        while character is not None:
            if character == "?":
                self.push(("any",))
            elif character == "*":
                self.star()
            elif character == "[":
                self.character_class()
            elif character == "{":
                self.alternates.append(len(self.branches))
                self.branches.append([])
            elif character == "}":
                if not self.alternates:
                    raise _Unparsed()
                start = self.alternates.pop()
                branches = self.branches[start:]
                del self.branches[start:]
                self.push(("alternates", branches))
            elif character == "," and self.alternates:
                self.branches.append([])
            elif character == "\\":
                escaped = self.bump()
                if escaped is None:
                    raise _Unparsed()
                self.push(("literal", escaped))
            else:
                self.push(("literal", character))
            character = self.bump()
        if len(self.branches) > 1:
            raise _Unparsed()
        return self.branches[0]


def _bytes(character):
    return "".join(f"\\x{byte:02x}" for byte in character.encode("utf-8", "surrogatepass"))


def _expression(tokens):
    # Adjacent `*`s as one, which match the same: a run of them would make the backtracking matcher try every way to
    # share a name between them.
    parts = []
    for index, token in enumerate(tokens):
        kind = token[0]
        if kind == "zero-or-more" and index > 0 and tokens[index - 1][0] == "zero-or-more":
            continue
        if kind == "literal":
            parts.append(_bytes(token[1]))
        elif kind == "any":
            parts.append(_NOT_SEPARATOR)
        elif kind == "zero-or-more":
            parts.append(_NOT_SEPARATOR + "*")
        elif kind == "recursive-prefix":
            parts.append(f"(?:{_SEPARATOR}?|{_ANY_BYTE}*{_SEPARATOR})")
        elif kind == "recursive-suffix":
            parts.append(f"{_SEPARATOR}{_ANY_BYTE}*")
        elif kind == "recursive-zero-or-more":
            parts.append(f"(?:{_SEPARATOR}|{_SEPARATOR}{_ANY_BYTE}*{_SEPARATOR})")
        elif kind == "class":
            members = "".join(_bytes(start) if start == end else f"{_bytes(start)}-{_bytes(end)}" for start, end in token[2])
            parts.append(f"[{'^' if token[1] else ''}{members}]")
        else:
            branches = [branch for branch in map(_expression, token[1]) if branch]
            if branches:
                parts.append(f"(?:{'|'.join(branches)})")
    return "".join(parts)


def _matcher(glob):
    """`glob` as a compiled bytes pattern, or None when the runner's matcher doesn't compile it."""
    try:
        tokens = _Parser(glob).parse()
    except _Unparsed:
        return None
    source = _ANY_BYTE + "*" if tokens == [("recursive-prefix",)] else _expression(tokens)
    return re.compile(source.encode("ascii"))


def _inside(entry, path):
    return entry == "" or path == entry or path.startswith(entry + "/")


def _within_declared(scope, path):
    """Whether `path` (repository-relative) is within `scope` as the runner reads a declared one: it is, or is inside,
    one of its files or directories, or it or a directory holding it matches one of its globs."""
    for entry in scope:
        if _inside(entry, path):
            return True
        pattern = _matcher(entry) if _GLOB_CHARACTERS.intersection(entry) else None
        if pattern is None:
            continue
        encoded = path.encode("utf-8", "surrogateescape")
        if pattern.fullmatch(encoded) or any(
            pattern.fullmatch(encoded[:at]) for at, byte in enumerate(encoded) if byte == ord("/")
        ):
            return True
    return False
