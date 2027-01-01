"""The TypeScript and Python SDKs (and the Node and Python helpers) start programs through one recorded place each, so a
run lists what that code started. In the Python SDK this module is that place: the tool runner (`request.run`) and the SDK's own Git start their programs
through `_launch` and `_run`, which record each (`started()`). When the runner asks (`PROJECTIONS_REPORT_STARTED=1`) the
extractor reports the record beside its extraction or failure report as `started` (docs/contracts/extractor-started.md),
which the runner adds to its own. The record is an audit trail of our own code, not a guarantee: what those programs
start, and what third-party libraries start internally, is invisible to it."""

import os
import subprocess
import threading

# The variable the runner sets, to `1`, when it reads `started` beside the extraction or failure report: without it, an
# extractor reports nothing, as a runner that doesn't read the name would reject it.
REPORT_STARTED = "PROJECTIONS_REPORT_STARTED"
# The most starts one extraction reports: the latest, as a run's log keeps the latest.
_MAX_STARTED = 100
# The most characters of a start's program, purpose, directory or reason reported, so a report stays small.
_MAX_FIELD_CHARS = 512

# The latest `_MAX_STARTED` starts, oldest first, each as `started` carries it.
_starts = []
_lock = threading.Lock()


def _cut(text):
    """`text`, cut to `_MAX_FIELD_CHARS` characters with an ellipsis."""
    return text if len(text) <= _MAX_FIELD_CHARS else text[:_MAX_FIELD_CHARS] + "\u2026"


class _Start:
    """A start the code that made it may say the end of."""

    def __init__(self, entry):
        self._entry = entry

    @property
    def running(self):
        """Whether nothing has said how it ended yet."""
        return self._entry["outcome"] == "running"

    def _set(self, outcome, **fields):
        with _lock:
            for name in ("exitCode", "reason"):
                self._entry.pop(name, None)
            self._entry.update(outcome=outcome, **fields)

    def ended(self, returncode):
        """It ended with `returncode`: its exit code, or the signal that ended it, negated, as `subprocess` says it."""
        if returncode >= 0:
            self._set("exited", exitCode=returncode)
        else:
            self._set("ended", reason=f"ended by signal {-returncode}")

    def stopped(self):
        """The code that started it stopped it (it wrote too much, or wasn't needed any more)."""
        self._set("stopped")

    def not_started(self, reason):
        """It couldn't start, for `reason`."""
        self._set("not-started", reason=_cut(str(reason)))


def _record(program, purpose, cwd):
    """Records a start of `program` for `purpose` in `cwd` (this process's when `None`, and relative to it when
    relative), running until its handle says otherwise."""
    entry = {"program": _cut(os.fsdecode(program))}
    spoken = (purpose or "").strip()
    if spoken:
        entry["purpose"] = _cut(spoken)
    entry["directory"] = _cut(os.path.abspath(os.fsdecode(cwd) if cwd is not None else os.curdir))
    entry["outcome"] = "running"
    with _lock:
        _starts.append(entry)
        del _starts[:-_MAX_STARTED]
    return _Start(entry)


def _launch(argv, purpose, **options):
    """Starts `argv` as `subprocess.Popen` does, with `options`, recorded as started: the process and its `_Start`, to
    say how it ended."""
    start = _record(argv[0], purpose, options.get("cwd"))
    try:
        process = subprocess.Popen(argv, **options)  # noqa: S603 - an argument list, never a shell's
    except OSError as error:
        start.not_started(error)
        raise
    return process, start


def _run(argv, purpose, *, check=False, **options):
    """Runs `argv` to its end as `subprocess.run` does, with `options`, recorded with how it ended."""
    start = _record(argv[0], purpose, options.get("cwd"))
    try:
        done = subprocess.run(argv, check=False, **options)  # noqa: S603 - an argument list, never a shell's
    except OSError as error:
        start.not_started(error)
        raise
    start.ended(done.returncode)
    if check:
        done.check_returncode()
    return done


def started():
    """The programs this process started, oldest first, as `started` carries them: at most 100, the latest."""
    with _lock:
        return [dict(entry) for entry in _starts]


def _reporting():
    """Whether the runner asked for `started`: `PROJECTIONS_REPORT_STARTED` is `1`."""
    return os.environ.get(REPORT_STARTED) == "1"


def _with_started(document):
    """`document` (an extraction or a failure report) with `started` when the runner asks for it and there is any;
    otherwise as it is, as a runner that doesn't ask would reject the name."""
    starts = started()
    if not _reporting() or not starts:
        return document
    return dict(document, started=starts)
