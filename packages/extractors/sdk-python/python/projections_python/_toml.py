"""Reading TOML: the standard library's `tomllib` where Python has it (3.11 and newer), else the copy of `tomli` the
library ships (`_vendor`), which `tomllib` is."""

from __future__ import annotations

import re
from typing import Any

try:
    import tomllib as _parser
except ImportError:  # Python 3.9 and 3.10
    from ._vendor import tomli as _parser  # type: ignore[no-redef]

# Where the parser says it failed, at the end of its message: `(at line 3, column 7)` or `(at end of document)`.
_WHERE = re.compile(r"\s*\((?:at line (\d+), column (\d+)|at end of document)\)\s*\Z")


class TomlError(ValueError):
    """A document that doesn't parse as TOML: the parser's `message`, and the `line` and `column` it failed at, from 1,
    where it says."""

    def __init__(self, message: str, line: int | None, column: int | None) -> None:
        super().__init__(message)
        #: What the parser says is wrong, without where.
        self.message = message
        #: The line it failed at, or `None`.
        self.line = line
        #: The column, in characters, it failed at, or `None`.
        self.column = column


def loads(text: str) -> dict[str, Any]:
    """`text` parsed as a TOML document; `TomlError` when it isn't one."""
    try:
        return _parser.loads(text)
    except _parser.TOMLDecodeError as error:
        raise _located(str(error), text) from error


def _located(said: str, text: str) -> TomlError:
    """The `TomlError` the parser's message `said` is, for the document `text`."""
    where = _WHERE.search(said)
    if where is None:
        return TomlError(said.strip(), None, None)
    message = said[: where.start()].strip()
    if where.group(1) is not None:
        return TomlError(message, int(where.group(1)), int(where.group(2)))
    else:
        line = text.count("\n") + 1
        column = len(text) - (text.rfind("\n") + 1) + 1
        return TomlError(message, line, column)
