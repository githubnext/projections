"""Which interpreter parses the sources. It runs isolated and imports only its standard library, but the interpreter itself
must not be one the examined repository controls: a script named `python3`, or an interpreter whose `pyvenv.cfg` points
its standard library into the repository. So every interpreter is resolved to the file it runs, through `PATH` and
symlinks, before it runs, and one inside the repository is passed over or refused (`resolve`). `projections doctor` and
`explore` resolve the interpreter they ask for its version the same way, in Rust
(`packages/extractors/python-api/src/interpreter.rs`)."""

from __future__ import annotations

import os
from pathlib import PurePath


class InterpreterError(Exception):
    """An interpreter that can't run: missing, or inside the repository."""


def resolve(program: str, path: str | None, repositories: list[str]) -> str:
    """The interpreter file `program` names: an absolute path as it is, or the first `program` on `path` outside the
    repository. One inside `repositories` (canonical directories), or linking into one, is refused, and on `path` passed
    over, so a virtual environment the repository holds never runs. A relative path with a separator
    (`.venv/bin/python`) names a file inside the repository, so it is refused without looking."""
    if os.path.isabs(program):
        if _inside(program, repositories):
            raise InterpreterError(
                f"{program} is inside the repository, which controls what it runs; name an interpreter outside it in "
                "inputs.python"
            )
        return program
    if "/" in program or "\\" in program:
        raise InterpreterError(
            f"{program} is a path inside the repository, which controls what it runs; name an interpreter on PATH "
            "(python3.12) or by its absolute path"
        )
    found = _on_path(program, path)
    for file in found:
        if not _inside(file, repositories):
            return file
    if not found:
        raise InterpreterError(f"{program} isn't on PATH")
    else:
        raise InterpreterError(
            f"{program} is on PATH only inside the repository ({found[0]}), which controls what it runs; put another on "
            "PATH or name one in inputs.python"
        )


def repositories(request: dict) -> list[str]:
    """The directories holding the examined repository, canonical: its root and the working checkout, where there are any
    on disk, and, for a commit read from Git objects, which has neither, its Git directory, the working tree holding it
    and its linked worktrees, one of which the run may have started in. No interpreter inside them runs (`resolve`)."""
    repository = request.get("repository") or {}
    directories = [repository.get(key) for key in ("root", "checkout")]
    git = (repository.get("git") or {}).get("directory")
    if isinstance(git, str):
        directories.append(git)
        if os.path.basename(os.path.normpath(git)) == ".git":
            directories.append(os.path.dirname(os.path.normpath(git)))
        directories.extend(_linked_worktrees(git))
    return [os.path.realpath(directory) for directory in directories if isinstance(directory, str) and os.path.exists(directory)]


def _linked_worktrees(git: str) -> list[str]:
    """The working trees of the Git directory `git`'s linked worktrees: each `worktrees/<name>/gitdir` names the `.git`
    file at the top of one."""
    worktrees = os.path.join(git, "worktrees")
    found = []
    for name in sorted(os.listdir(worktrees)) if os.path.isdir(worktrees) else []:
        try:
            with open(os.path.join(worktrees, name, "gitdir"), encoding="utf-8") as file:
                named = file.read().strip()
        except OSError:
            continue
        found.append(os.path.dirname(os.path.join(worktrees, name, named)))
    return found


def _inside(file: str, repositories: list[str]) -> bool:
    """Whether `file`, as it is named, as its directory resolves through links (a checkout reached through a link to it,
    whose virtual environment links its interpreter out of it) or as it resolves itself, is inside one of
    `repositories`."""
    canonical = os.path.realpath(file) if os.path.exists(file) else file
    directory = os.path.join(os.path.realpath(os.path.dirname(file)), os.path.basename(file))
    return any(_starts_with(named, repository) for named in (file, directory, canonical) for repository in repositories)


def _starts_with(file: str, directory: str) -> bool:
    """Whether `file` is `directory` or inside it, comparing whole components."""
    parts, prefix = PurePath(file).parts, PurePath(directory).parts
    return parts[: len(prefix)] == prefix


def _on_path(program: str, path: str | None) -> list[str]:
    """Every file named `program` (or, on Windows, `program.exe`) in the directories of `path`, in order, as absolute
    paths, so the file checked is the one that runs from any directory."""
    if path is None:
        return []
    names = [program]
    if os.name == "nt":
        names.append(f"{program}.exe")
    return [
        candidate
        for directory in _split_path(path, os.name == "nt")
        for candidate in (os.path.abspath(os.path.join(directory, name)) for name in names)
        if os.path.isfile(candidate)
    ]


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
