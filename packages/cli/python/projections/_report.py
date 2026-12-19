"""What an extractor reports besides its extraction: `warn()` reports something about the revision without failing,
written beside the extraction as one of its `warnings`, and `fail()` ends the extractor with why it failed, as a failure
report on stdout (docs/contracts/extractors.md#failures-and-warnings). The TypeScript, Rust and Go SDKs report the
same shapes."""

import json
import os
import re
import shlex
import subprocess
import sys
import threading
from collections.abc import Mapping

from ._contract import MAX_WARNINGS, PROTOCOL_VERSION
from ._messages import _described, _quoted, _say

_warnings = []


def _diagnostic(given, label):
    """`given` checked, without its unset fields: a message (a string is one), and a location and code if it has them."""
    value = {"message": given} if isinstance(given, str) else given
    if not isinstance(value, Mapping):
        raise TypeError(_say("diagnostic_not_object", label=label, kind=_described(value)))
    message = value.get("message")
    if not isinstance(message, str) or not message.strip():
        raise TypeError(_say("diagnostic_needs_message", label=label, message=_quoted(message)))
    for name in ("path", "code"):
        if value.get(name) is not None and not isinstance(value[name], str):
            raise TypeError(_say("diagnostic_field_not_string", label=label, field=name, value=_quoted(value[name])))
    for name in ("line", "column"):
        field = value.get(name)
        if field is not None and (isinstance(field, bool) or not isinstance(field, int) or field < 1):
            raise TypeError(_say("diagnostic_field_not_positive", label=label, field=name, value=_quoted(field)))
    return {name: value[name] for name in ("message", "path", "line", "column", "code") if value.get(name) is not None}


def _diagnostic_text(diagnostic):
    """`src/app.py:12 E1: message`: its location, its code and its message, as much of them as it has."""
    location = None
    if "path" in diagnostic:
        parts = [diagnostic["path"]]
        if "line" in diagnostic:
            parts.append(str(diagnostic["line"]))
            if "column" in diagnostic:
                parts.append(str(diagnostic["column"]))
        location = ":".join(parts)
    code, message = diagnostic.get("code"), diagnostic["message"]
    if location is not None and code is not None:
        return f"{location} {code}: {message}"
    if location is not None:
        return f"{location}: {message}"
    if code is not None:
        return f"{code}: {message}"
    return message


def warn(warning):
    """Reports `warning` about the examined revision without failing: a message, or a dict with a `message` and, where
    known, its `path` (relative to the project), `line`, `column` and `code`. `result()` writes it beside the extraction
    among its `warnings`, which Projections records with the saved extraction's limitations; it also goes to stderr. At
    most `MAX_WARNINGS` are kept."""
    checked = _diagnostic(warning, "A warning")
    sys.stderr.write(f"warning: {_diagnostic_text(checked)}\n")
    if len(_warnings) < MAX_WARNINGS:
        _warnings.append(checked)


# Held while a document goes to stdout and is recorded as written: an extraction, a failure report, or an uncaught
# exception's, from any thread, so two never interleave and only the first is written.
_stdout_lock = threading.RLock()


def fail(summary, first=None):
    """Ends the extractor because it failed for `summary`, the first error it found being `first` (a message, or a dict
    as `warn()` takes): writes the failure report to stdout, with the warnings reported so far, and the failure to
    stderr, and exits with status 1. Projections then names that error as the reason."""
    if not isinstance(summary, str) or not summary.strip():
        raise TypeError(_say("fail_needs_summary", function="fail()", summary=_quoted(summary)))
    located = None if first is None else _diagnostic(first, "The first error")
    failure = {"summary": summary}
    if located is not None:
        failure["first"] = located
    report = {"protocolVersion": PROTOCOL_VERSION, "failure": failure}
    if _warnings:
        report["warnings"] = _warnings
    with _stdout_lock:
        # Unless stdout already holds its one document, as when an exception's report came first.
        if not _extracted:
            _write_stdout(json.dumps(_well_formed(report), ensure_ascii=False, separators=(",", ":")))
            # Stdout holds its one document now: an exception raised while the extractor exits is the log's alone.
            _extracted.append(True)
    stop = "" if summary.endswith((".", "!", "?", ":")) else "."
    said = f"{summary}{stop} First: {_diagnostic_text(located)}" if located is not None else summary
    sys.stderr.write(f"error: {said}\n")
    sys.stderr.flush()
    raise SystemExit(1)


# How many errors deep a failure's summary follows an exception's cause (`raise … from …`): a cycle ends there.
_MAX_CAUSES = 16
# The most characters a summary of an uncaught exception keeps, as the Rust SDK's: a reason is one line someone reads.
_MAX_SUMMARY_CHARS = 1000
# A shell command's leading `NAME=value`, which sets the program's environment, perhaps with a token: never its name.
_ASSIGNMENT = re.compile(r"[A-Za-z_][A-Za-z0-9_]*=")
# A shell command's word that can only be a program's name or path. Any other (`(TOKEN=…`, `{`, `$(…)`) is shell syntax
# whose words can hold a token, so the command isn't named.
_PROGRAM = re.compile(r"[\w./\\:+-]+")
# Unicode's White_Space characters, where a summary may be cut: what ends a URL in running text for the runner's
# credential redaction (Rust's `char::is_whitespace`). `str.isspace` also takes the information separators U+001C to
# U+001F, which can be inside a URL's password.
_WHITE_SPACE = frozenset(
    "\t\n\v\f\r \x85\xa0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a"
    "\u2028\u2029\u202f\u205f\u3000"
)
# Whether stdout holds its one document, the extraction `result()` wrote or a failure report: a failure after it is the
# log's alone.
_extracted = []


def _message_of(error):
    """What an exception says, or nothing when its `__str__` itself fails: the report is still written. A lone surrogate
    (a POSIX file name's undecodable byte) is escape text, since the report must encode as UTF-8."""
    try:
        return str(error).encode("utf-8", "backslashreplace").decode("utf-8").strip()
    except Exception:  # noqa: BLE001 - any failure to say it leaves the shared words
        return ""


def _program_of(command):
    """The program a subprocess's command runs, or `None` when that can't be told safely: only a plain name or path
    (`_PROGRAM`) names it, since shell syntax around it can hold a token. An argument list's program is its first
    element, which with `shell=True` is itself a command line. A command line's is its first word past any `NAME=value`
    it sets first."""
    if isinstance(command, os.PathLike):
        program = os.fsdecode(command)
    elif isinstance(command, (str, bytes)):
        words = [word for word in shlex.split(os.fsdecode(command)) if not _ASSIGNMENT.match(word)]
        program = words[0] if words else None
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
    except Exception:  # noqa: BLE001 - a command that can't be read is named as any command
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


def _failure_summary(error):
    """A failure's summary: the exception's message, then each of its causes' (`raise … from …`), outermost first and
    joined with `: `, as the Rust SDK joins an error's chain, cut as `_bounded` cuts it; the shared words when they say
    nothing. A failed subprocess says only its program and how it ended (`_tool_failure`), and ends the chain there."""
    parts = []
    at = error
    for _ in range(_MAX_CAUSES):
        if at is None:
            break
        tool = _tool_failure(at)
        if tool is not None:
            if tool not in parts:
                parts.append(_message_of(tool))
            break
        message = _message_of(at)
        if message and message not in parts:
            parts.append(message)
        try:
            at = at.__cause__
        except Exception:  # noqa: BLE001 - a chain that can't be read ends here
            break
    if not parts:
        return _say("extractor_failed")
    return _bounded(": ".join(parts))


def _bounded(text):
    """`text` when it has at most `_MAX_SUMMARY_CHARS` characters, else at most that many of them followed by an
    ellipsis, as the Rust SDK cuts a summary. A cut inside a word keeps none of that word: a URL cut before its `@host`
    would keep credentials no redaction can recognise."""
    if len(text) <= _MAX_SUMMARY_CHARS:
        return text
    end = _MAX_SUMMARY_CHARS
    while end > 0 and text[end] not in _WHITE_SPACE:
        end -= 1
    return f"{text[:end].rstrip(''.join(_WHITE_SPACE))}…"


def _well_formed(value):
    """`value` with every string in it UTF-8 can encode: a lone surrogate (`\\udcff`, from an undecodable byte) is
    written out as that escape's text, as a summary shows it, rather than losing the report when it is encoded."""
    if isinstance(value, str):
        return value.encode("utf-8", "backslashreplace").decode("utf-8")
    if isinstance(value, dict):
        return {_well_formed(key): _well_formed(item) for key, item in value.items()}
    if isinstance(value, list):
        return [_well_formed(item) for item in value]
    return value


def _write_stdout(text):
    # UTF-8 whatever the locale's encoding, as `result()` writes the extraction.
    sys.stdout.flush()
    buffer = getattr(sys.stdout, "buffer", None)
    if buffer is not None:
        buffer.write(text.encode("utf-8"))
        buffer.flush()
    else:
        sys.stdout.write(text)
        sys.stdout.flush()


def _report_uncaught(error):
    """Writes an uncaught exception's failure report, unless stdout already holds its document, and its line on stderr."""
    summary = _failure_summary(error)
    with _stdout_lock:
        if not _extracted:
            report = {"protocolVersion": PROTOCOL_VERSION, "failure": {"summary": summary}}
            if _warnings:
                report["warnings"] = _warnings
            _write_stdout(json.dumps(_well_formed(report), ensure_ascii=False, separators=(",", ":")))
            _extracted.append(True)
    sys.stderr.write(f"error: {summary}\n")


def _report_failures():
    """Makes every exception the extractor doesn't catch a failure report, as `fail()` writes one: its summary is the
    exception's messages, with the warnings reported so far, on stdout, and the traceback on stderr, the run's log; the
    extractor then exits as Python does. That includes a `BaseException` such as `KeyboardInterrupt`; Python never hooks
    `SystemExit`, the extractor's own exit. An exception a worker thread doesn't catch ends the extractor too, with status
    1, so it can't go on to write a partial extraction. Reading the request from stdin calls it."""
    if getattr(sys.excepthook, "_projections", False):
        return
    shown = sys.excepthook
    shown_in_thread = threading.excepthook

    def hook(kind, error, traceback):
        _report_uncaught(error)
        shown(kind, error, traceback)

    def end(status):
        # The extractor ends here whatever showing the error did: a hook or stderr that raises can't let it go on.
        try:
            sys.stderr.flush()
        except Exception:  # noqa: BLE001 - the exit still comes
            pass
        os._exit(status)

    def thread_hook(uncaught):
        if uncaught.exc_type is SystemExit:
            # fail() in a worker ends the extractor with its status, as it would on the main thread.
            code = uncaught.exc_value.code
            if code not in (None, 0):
                end(code if isinstance(code, int) else 1)
            shown_in_thread(uncaught)
            return
        try:
            _report_uncaught(uncaught.exc_value)
            shown_in_thread(uncaught)
        finally:
            end(1)

    hook._projections = True
    sys.excepthook = hook
    threading.excepthook = thread_hook
