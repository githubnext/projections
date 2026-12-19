"""A failed subprocess, as a failure's summary says it (_report.py): its program and how it ended, and every line of what
it was given or wrote, which no summary repeats (docs/contracts/extractors.md#failures-and-warnings)."""

import os
import re
import shlex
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
# operators, which could make it run on past the next word (after `shlex`, a quoted value holds the white space).
_PLAIN_ASSIGNMENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=[^\s'\"\\`$(){};&|<>]*")
_PROGRAM = re.compile(r"[\w./\\:+-]+")


def _program_of(command):
    """The program a subprocess's command runs, or `None` when that can't be told safely: only a plain name or path
    (`_PROGRAM`) names it, since shell syntax around it can hold a token. An argument list's program is its first
    element, which with `shell=True` is itself a command line. A command line's is its first word past any plain
    `NAME=value` it sets first (`_PLAIN_ASSIGNMENT`): a value with shell syntax can run on past its word."""
    if isinstance(command, os.PathLike):
        program = os.fsdecode(command)
    elif isinstance(command, (str, bytes)):
        program = None
        for word in shlex.split(os.fsdecode(command)):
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
    code = getattr(error, "returncode", None)
    if isinstance(code, int) and code < 0:
        return f"{program} was stopped by signal {-code}"
    if isinstance(code, int):
        return f"{program} exited with exit code {code}"
    return f"{program} failed"


def _held_by(error):
    """The exceptions `error` holds: an exception group's, then its cause and its context; none when they can't be
    read, which nothing can find behind."""
    try:
        held = list(error.exceptions) if isinstance(getattr(error, "exceptions", None), tuple) else []
        return [*held, error.__cause__, error.__context__]
    except BaseException:  # noqa: BLE001 - nothing can be found behind what can't be read
        return []


def _held_tool(error):
    """The first failed subprocess `error` holds, through causes, contexts and an exception group's members, and whether
    the search finished within `_MAX_FAILURE_ERRORS` exceptions: past that, one may be held unseen."""
    seen = set()
    pending = [error]
    while pending:
        at = pending.pop(0)
        if at is None or id(at) in seen:
            continue
        seen.add(id(at))
        if len(seen) > _MAX_FAILURE_ERRORS:
            return None, False
        if isinstance(at, subprocess.SubprocessError):
            return at, True
        pending.extend(_held_by(at))
    return None, True
