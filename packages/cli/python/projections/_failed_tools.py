"""A failed subprocess, as a failure's summary says it (_report.py): how it ended, and nothing it was given or wrote
(docs/contracts/extractors.md#failures-and-warnings)."""

import builtins
import inspect
import subprocess


# How many exceptions, through causes, contexts and an exception group's, a failure's summary searches for failed
# subprocesses whose text it must not repeat.
_MAX_FAILURE_ERRORS = 256
# What a failure's summary calls a failed subprocess: Projections names a program only from its own tool runner
# (.decisions/0033-no-shell-string-parsing.md).
_A_COMMAND = "A command"


def _tool_failure(error):
    """What a subprocess that failed (`CalledProcessError`, `TimeoutExpired`) says: how it ended, never its program, its
    command or what it wrote. Those can hold a token, and the summary is shared beyond the run's log, which keeps the
    whole error. Its program isn't named either: `cmd` is a command line or an argument list, and a list given with
    `shell=True` is a command line too, which Projections never parses. `None` for any other exception."""
    if _never_started(error):
        return f"{_A_COMMAND} failed"
    if not isinstance(error, subprocess.SubprocessError):
        return None
    if isinstance(error, subprocess.TimeoutExpired):
        return f"{_A_COMMAND} timed out"
    try:
        code = getattr(error, "returncode", None)
    except BaseException:  # noqa: BLE001 - how it ended can't be read: it failed
        code = None
    # Only a plain int is said: a subclass's own comparison and text could say anything.
    if type(code) is int and code < 0:
        return f"{_A_COMMAND} was stopped by signal {-code}"
    if type(code) is int:
        return f"{_A_COMMAND} exited with exit code {code}"
    return f"{_A_COMMAND} failed"


def _never_started(error):
    """Whether `error` is the `OSError` `subprocess` raised for a command it couldn't start, as its traceback's frames
    say: its file is the command, the whole of it when given as one string."""
    if not isinstance(error, OSError):
        return False
    try:
        frame = error.__traceback__
        while frame is not None:
            if frame.tb_frame.f_code.co_filename == subprocess.__file__:
                return True
            frame = frame.tb_next
    except BaseException:  # noqa: BLE001 - one whose frames can't be read may be one
        return True
    return False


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
        if isinstance(at, subprocess.SubprocessError) or _never_started(at):
            return at, True
        # A group's members are required: a real one's, and any whose class defines them (a backport's), which a getter
        # raising AttributeError mustn't pass off as absent.
        group = isinstance(at, getattr(builtins, "BaseExceptionGroup", ())) or _defines(at, "exceptions")
        links = [_attribute(at, "exceptions", group), _attribute(at, "__cause__", True), _attribute(at, "__context__", True)]
        if any(link is _UNREADABLE for link in links):
            return None, False
        members, cause, context = links
        # Members not held as a plain tuple or list can't be read without running their own code: they may hold one.
        if members is not None and type(members) not in (tuple, list):
            return None, False
        try:
            held = [*(members or ()), cause, context]
        except BaseException:  # noqa: BLE001 - a group whose members can't be read may hold one
            return None, False
        for link in held:
            if link is None:
                continue
            if len(seen) + len(pending) >= _MAX_FAILURE_ERRORS:
                return None, False
            pending.append(link)
    return None, True
