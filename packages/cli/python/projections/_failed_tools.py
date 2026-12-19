"""A failed subprocess, as a failure's summary says it (_report.py): how it ended, and nothing it was given or wrote
(docs/contracts/extractors.md#failures-and-warnings)."""

import subprocess


# What a failure's summary calls a failed subprocess: Projections names a program only from its own tool runner
# (.decisions/0033-no-shell-string-parsing.md).
_A_COMMAND = "A command"


def _tool_failure(error):
    """What a subprocess that failed (`CalledProcessError`, `TimeoutExpired`) says: how it ended, never its program, its
    command or what it wrote. Those can hold a token, and the summary is shared beyond the run's log, which keeps the
    whole error. Its program isn't named either: `cmd` is a command line or an argument list, and a list given with
    `shell=True` is a command line too, which Projections never parses. `None` for any other exception. Its class is
    asked of its type, never its own `__class__`, which could run anything."""
    kind = type(error)
    if not issubclass(kind, subprocess.SubprocessError):
        return None
    if issubclass(kind, subprocess.TimeoutExpired):
        return f"{_A_COMMAND} timed out"
    try:
        code = getattr(error, "returncode", None)
        # Only a plain int is said: a subclass's own comparison and text could say anything.
        if type(code) is int and code < 0:
            return f"{_A_COMMAND} was stopped by signal {-code}"
        if type(code) is int:
            return f"{_A_COMMAND} exited with exit code {code}"
    except BaseException:  # noqa: BLE001 - how it ended can't be read or said: it failed
        pass
    return f"{_A_COMMAND} failed"
