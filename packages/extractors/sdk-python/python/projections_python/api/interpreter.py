"""Which interpreter parses the sources. It runs isolated and imports only its standard library. Every interpreter is
resolved to the file it runs on `PATH` before it runs (`resolve`). `projections doctor` and `explore` resolve the
interpreter they ask for its version the same way, in Rust (`packages/extractors/python-api/src/interpreter.rs`)."""

from __future__ import annotations

import os
from pathlib import PurePosixPath, PureWindowsPath


class InterpreterError(Exception):
    """An interpreter that can't run: missing, or named by a relative path."""


def resolve(program: str, path: str | None) -> str:
    """The interpreter file `program` names: an absolute path as it is, or the first `program` in an absolute directory of
    `path`. A relative path with a separator (`.venv/bin/python`) names a file from wherever the caller runs, so it is
    refused without looking."""
    if os.path.isabs(program):
        return program
    if "/" in program or "\\" in program:
        raise InterpreterError(
            f"{program} is a relative path; name an interpreter on PATH (python3.12) or by its absolute path"
        )
    found = _on_path(program, path)
    if not found:
        raise InterpreterError(f"{program} isn't on PATH")
    return found[0]


def _on_path(program: str, path: str | None) -> list[str]:
    """Every file named `program` (or, on Windows, `program.exe`) in the absolute directories of `path`, in order. A
    relative one names a directory from wherever the caller runs, so it is passed over, as the runner's own lookup and
    `projections doctor`'s pass it over."""
    if path is None:
        return []
    names = [program]
    if os.name == "nt":
        names.append(f"{program}.exe")
    return [
        candidate
        for directory in _split_path(path, os.name == "nt")
        if _absolute(directory, os.name == "nt")
        for candidate in (os.path.join(directory, name) for name in names)
        if os.path.isfile(candidate)
    ]


def _absolute(directory: str, windows: bool) -> bool:
    """Whether `directory` is absolute as Rust's `Path::is_absolute` reads it: on Windows, with a drive and a root
    (`C:\\Tools`), never one relative to the current drive (`\\Tools`), which `os.path.isabs` takes for absolute before
    Python 3.13."""
    return (PureWindowsPath(directory) if windows else PurePosixPath(directory)).is_absolute()


def _split_path(path: str, windows: bool) -> list[str]:
    """The directories of the search path `path`, as Rust's `std::env::split_paths` reads them: on Windows, separated by
    `;` outside double quotes, which are removed (`"C:\\Program Files\\Python"`); elsewhere, by `:`."""
    if not windows:
        return path.split(":")
    directories, current, quoted = [], "", False
    for character in path:
        if character == '"':
            quoted = not quoted
        elif character == ";" and not quoted:
            directories.append(current)
            current = ""
        else:
            current += character
    return [*directories, current]
