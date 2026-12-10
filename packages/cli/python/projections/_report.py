"""What an extractor reports besides its extraction: `warn()` reports something about the revision without failing,
written beside the extraction as one of its `warnings`, and `fail()` ends the extractor with why it failed, as a failure
report on stdout (docs/contracts/extractors.md#failures-and-warnings). The TypeScript, Rust and Go SDKs report the
same shapes."""

import json
import sys
from collections.abc import Mapping

from ._messages import _described, _quoted

#: The most warnings one extraction reports; the rest are dropped.
MAX_WARNINGS = 20

_warnings = []


def _diagnostic(given, label):
    """`given` checked, without its unset fields: a message (a string is one), and a location and code if it has them."""
    value = {"message": given} if isinstance(given, str) else given
    if not isinstance(value, Mapping):
        raise TypeError(f"{label} must be a string or an object with a message, not {_described(value)}")
    message = value.get("message")
    if not isinstance(message, str) or not message.strip():
        raise TypeError(f"{label} needs a message, a nonempty string, not {_quoted(message)}")
    for name in ("path", "code"):
        if value.get(name) is not None and not isinstance(value[name], str):
            raise TypeError(f"{label}'s {name} must be a string, not {_quoted(value[name])}")
    for name in ("line", "column"):
        field = value.get(name)
        if field is not None and (isinstance(field, bool) or not isinstance(field, int) or field < 1):
            raise TypeError(f"{label}'s {name} must be a whole number from 1, not {_quoted(field)}")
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


def fail(summary, first=None):
    """Ends the extractor because it failed for `summary`, the first error it found being `first` (a message, or a dict
    as `warn()` takes): writes the failure report to stdout, with the warnings reported so far, and the failure to
    stderr, and exits with status 1. Projections then names that error as the reason."""
    if not isinstance(summary, str) or not summary.strip():
        raise TypeError(f"fail() needs a summary, a nonempty string, not {_quoted(summary)}")
    located = None if first is None else _diagnostic(first, "The first error")
    failure = {"summary": summary}
    if located is not None:
        failure["first"] = located
    # The extractor protocol's version.
    report = {"protocolVersion": 0, "failure": failure}
    if _warnings:
        report["warnings"] = _warnings
    # UTF-8 whatever the locale's encoding, as `result()` writes the extraction.
    text = json.dumps(report, ensure_ascii=False, separators=(",", ":"))
    sys.stdout.flush()
    buffer = getattr(sys.stdout, "buffer", None)
    if buffer is not None:
        buffer.write(text.encode("utf-8"))
        buffer.flush()
    else:
        sys.stdout.write(text)
        sys.stdout.flush()
    stop = "" if summary.endswith((".", "!", "?", ":")) else "."
    said = f"{summary}{stop} First: {_diagnostic_text(located)}" if located is not None else summary
    sys.stderr.write(f"error: {said}\n")
    sys.stderr.flush()
    raise SystemExit(1)
