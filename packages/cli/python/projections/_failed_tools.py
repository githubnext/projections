"""A failed subprocess, as a failure's summary says it (_report.py): its program and how it ended, and every line of what
it was given or wrote, which no summary repeats (docs/contracts/extractors.md#failures-and-warnings)."""

import builtins
import inspect
import os
import re
import subprocess

from ._errors import _message_of

# How many exceptions, through causes, contexts and an exception group's, a failure's summary searches for failed
# subprocesses whose text it must not repeat.
_MAX_FAILURE_ERRORS = 256
# A shell command's leading `NAME=value`, which sets the program's environment, perhaps with a token: never its name.
_ASSIGNMENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=")
# A shell command's word that can only be a program's name or path. Any other (`(TOKEN=…`, `{`, `$(…)`) is shell syntax
# whose words can hold a token, so the command isn't named.
# A `NAME=value` that is one shell word as written: its value has no white space, quotes, escapes, expansions or
# operators, which could make it run on past the next word.
_PLAIN_ASSIGNMENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=[^\s'\"\\`$(){};&|<>]*")
# What separates a shell command line's words: only these blanks; a carriage return, say, is part of a word.
_SHELL_BLANKS = re.compile(r"[ \t\n]+")
_PROGRAM = re.compile(r"[\w./\\:+-]+")


def _program_of(command):
    """The program a subprocess's command runs, or `None` when that can't be told safely: only a plain name or path
    (`_PROGRAM`) names it, since shell syntax around it can hold a token. An argument list's program is its first
    element, which with `shell=True` is itself a command line. A command line's is its first word as written, split
    only where a shell splits it (`_SHELL_BLANKS`), past any plain `NAME=value` it sets first (`_PLAIN_ASSIGNMENT`): a
    quoted, escaped or expanded word can be another than it reads as, or run on past its word."""
    if isinstance(command, os.PathLike):
        program = os.fsdecode(command)
    elif isinstance(command, (str, bytes)):
        program = None
        for word in (word for word in _SHELL_BLANKS.split(os.fsdecode(command)) if word):
            if not _ASSIGNMENT.match(word):
                program = word
                break
            if not _PLAIN_ASSIGNMENT.fullmatch(word):
                break
    else:
        first = next(iter(command or []), None)
        program = os.fsdecode(first) if isinstance(first, (str, bytes, os.PathLike)) else None
    return program if program is not None and _PROGRAM.fullmatch(program) else None


def _tool_failure(error):
    """What a subprocess that failed (`CalledProcessError`, `TimeoutExpired`) says: its program and how it ended, as the
    Rust SDK's `Failure` says, never its command line or what it wrote. Those can hold a token, and the summary is shared
    beyond the run's log, which keeps the whole error. `None` for any other exception."""
    if not isinstance(error, subprocess.SubprocessError):
        return None
    try:
        program = _program_of(getattr(error, "cmd", None))
    except BaseException:  # noqa: BLE001 - a command that can't be read is named as any command
        program = None
    program = program or "A command"
    if isinstance(error, subprocess.TimeoutExpired):
        return f"{program} timed out"
    try:
        code = getattr(error, "returncode", None)
    except BaseException:  # noqa: BLE001 - how it ended can't be read: it failed
        code = None
    if isinstance(code, int) and code < 0:
        return f"{program} was stopped by signal {-code}"
    if isinstance(code, int):
        return f"{program} exited with exit code {code}"
    return f"{program} failed"


_UNREADABLE = object()


def _defines(error, name):
    """Whether `error` has an attribute `name` by its class or itself, without running a getter for it."""
    try:
        inspect.getattr_static(error, name)
    except AttributeError:
        return False
    except BaseException:  # noqa: BLE001 - one that can't be looked for may be there
        return True
    return True


def _attribute(error, name, required):
    """`error`'s attribute `name`, or `_UNREADABLE` when reading it raises; absent is `None` only for one not `required`,
    since a getter can raise `AttributeError` for an attribute every exception has."""
    try:
        return getattr(error, name) if required else getattr(error, name, None)
    except BaseException:  # noqa: BLE001 - an attribute that can't be read is told apart from one that's absent
        return _UNREADABLE


def _held_tool(error):
    """The first failed subprocess `error` holds, through causes, contexts and an exception group's members, and whether
    the search finished: one may be held unseen past `_MAX_FAILURE_ERRORS` exceptions, or behind a link that can't be
    read."""
    seen = set()
    pending = [error]
    while pending:
        at = pending.pop(0)
        if at is None or id(at) in seen:
            continue
        seen.add(id(at))
        if isinstance(at, subprocess.SubprocessError):
            return at, True
        # A group's members are required: a real one's, and any whose class defines them (a backport's), which a getter
        # raising AttributeError mustn't pass off as absent.
        group = isinstance(at, getattr(builtins, "BaseExceptionGroup", ())) or _defines(at, "exceptions")
        links = [_attribute(at, "exceptions", group), _attribute(at, "__cause__", True), _attribute(at, "__context__", True)]
        if any(link is _UNREADABLE for link in links):
            return None, False
        members, cause, context = links
        try:
            held = [*(members if isinstance(members, tuple) else ()), cause, context]
        except BaseException:  # noqa: BLE001 - a group whose members can't be read may hold one
            return None, False
        for link in held:
            if link is None:
                continue
            if len(seen) + len(pending) >= _MAX_FAILURE_ERRORS:
                return None, False
            pending.append(link)
    return None, True
