"""The library's failures, as its built-ins report them: a summary in their own words of what went wrong and what to do,
shared where others read it, and the error itself as the first error's message, which stays in the run's log
(.decisions/0034-failure-summaries-are-the-sdks-words.md). `main` writes one as the failure report with
`projections.fail`."""

from __future__ import annotations

import json

from projections import fail, warn

# How many errors deep a failure is looked for through an exception's causes: a cycle ends there.
_MAX_CAUSES = 16


class Failure(Exception):
    """A failure a built-in reports itself: its `summary`, in its own words, says what went wrong and what to do, and its
    `first` error (a message, or a dict with a `message` and, where known, its `path`, `line`, `column` and `code`) is
    the error itself."""

    def __init__(self, summary: str, first: str | dict | None = None) -> None:
        super().__init__(_said(summary, first))
        #: What went wrong and what to do, in the built-in's own words.
        self.summary = summary
        #: The first error, as `projections.fail` takes it, or `None`.
        self.first = first


def _said(summary: str, first: str | dict | None) -> str:
    """`summary`, then its first error's message: `The build failed. First: …`, as every SDK says a failure."""
    if first is None:
        return summary
    message = first if isinstance(first, str) else first.get("message", "")
    stop = "" if summary.endswith((".", "!", "?", ":")) else "."
    return f"{summary}{stop} First: {message}"


def found(error: BaseException | None) -> Failure | None:
    """The `Failure` `error` is, or was raised from or while handling, if any."""
    seen = set()
    for _ in range(_MAX_CAUSES):
        if error is None or id(error) in seen:
            return None
        seen.add(id(error))
        if isinstance(error, Failure):
            return error
        error = error.__cause__ or (None if error.__suppress_context__ else error.__context__)
    return None


def failing(summary: str, error: BaseException, path: str | None = None) -> Failure:
    """`error` reported as failing for `summary`, its own text the first error's message, at `path` when it names one. An
    error that already is or holds a `Failure` is kept, so the more precise summary wins."""
    held = found(error)
    if held is not None:
        return held
    first: dict = {"message": str(error)}
    if path is not None:
        first["path"] = path
    return Failure(summary, first)


def reported(report_text: str) -> tuple[str, dict | None, list] | None:
    """The summary, first error and warnings of the failure report `report_text`, the stdout of a helper that speaks the
    extractor protocol, or `None` when it isn't one."""
    try:
        value = json.loads(report_text)
    except ValueError:
        return None
    if not isinstance(value, dict) or value.get("protocolVersion") != 0 or isinstance(value.get("protocolVersion"), bool):
        return None
    failure = value.get("failure")
    summary = failure.get("summary") if isinstance(failure, dict) else None
    if not isinstance(summary, str) or not summary.strip():
        return None
    first = failure.get("first")
    if not (isinstance(first, dict) and isinstance(first.get("message"), str) and first["message"].strip()):
        first = None
    warnings = [warning for warning in value.get("warnings") or [] if isinstance(warning, dict)]
    return summary.strip(), first, warnings


def report(error: BaseException) -> None:
    """Ends the extractor with the `Failure` `error` holds, as its failure report, or raises `error` again for the SDK
    to report in its own words."""
    held = found(error)
    if held is None:
        raise error
    fail(held.summary, held.first)


def relay_warnings(warnings: list) -> None:
    """Reports each of `warnings`, a helper's, as the extractor's own."""
    for warning in warnings:
        warn(warning)
