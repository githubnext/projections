"""A failed subprocess, as a failure's summary says it (_report.py): how it ended, and nothing it was given or wrote
(docs/contracts/extractors.md#failures-and-warnings)."""

import subprocess

from ._tools import ToolError, _stopped_by


# What a failure's summary calls a failed subprocess: Projections names a program only from its own tool runner
# (.decisions/0033-no-shell-string-parsing.md).
_A_COMMAND = "A command"


def _tool_failure(error):
    """What a tool the SDK's runner ran says when it failed (`ToolError`): which tool and how, in the SDK's words. What a
    subprocess that failed (`CalledProcessError`, `TimeoutExpired`) says: how it ended, never its program, its
    command or what it wrote. Those can hold a token, and the summary is shared beyond the run's log, which keeps the
    whole error. Its program isn't named either: `cmd` is a command line or an argument list, and a list given with
    `shell=True` is a command line too, which Projections never parses. `None` for any other exception. Its class is
    asked of its type, never its own `__class__`, which could run anything."""
    kind = type(error)
    if not issubclass(kind, subprocess.SubprocessError):
        return None
    if issubclass(kind, ToolError):
        # A tool the SDK's own runner ran is named: the runner was given an argument list.
        words = _stored(error, "_words")
        return words if type(words) is str else f"{_A_COMMAND} failed"
    if issubclass(kind, subprocess.TimeoutExpired):
        return f"{_A_COMMAND} timed out"
    try:
        code = _stored(error, "returncode")
        # Only a plain int is said: a subclass's own comparison and text could say anything.
        if type(code) is int and code < 0:
            return f"{_A_COMMAND} was stopped by {_stopped_by(-code)}"
        if type(code) is int:
            return f"{_A_COMMAND} exited with exit code {code}"
    except BaseException:  # noqa: BLE001 - how it ended can't be read or said: it failed
        pass
    return f"{_A_COMMAND} failed"


def _tool_purpose(error):
    """The `purpose` a tool the SDK's runner ran was given, on one line, when `error` is one and it was; else `None`."""
    if not issubclass(type(error), ToolError):
        return None
    purpose = _stored(error, "purpose")
    return purpose if type(purpose) is str and purpose else None


def _stored(error, name):
    """`error`'s attribute `name` as its instance holds it, read through `BaseException`'s own `__dict__`, never a
    property or `__getattr__` of its class, which could run anything; `None` when it holds none."""
    return BaseException.__dict__["__dict__"].__get__(error).get(name)


def _next(error):
    """The exception `error` was raised from (`raise … from …`), else the one it was raised while handling unless that's
    suppressed, read through `BaseException`'s own descriptors, never a property of `error`'s class."""
    cause = BaseException.__dict__["__cause__"].__get__(error)
    if cause is not None or BaseException.__dict__["__suppress_context__"].__get__(error):
        return cause
    return BaseException.__dict__["__context__"].__get__(error)
