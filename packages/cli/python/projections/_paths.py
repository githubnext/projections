"""Paths in the examined revision (the paths-and-processes tier, docs/contracts/extractors.md#conformance): repository-
relative paths that never leave the repository, and files read without following a symlink, only when they are the
revision's own. As the Rust SDK's `paths` and the C# SDK's `RepositoryPaths` do."""

from __future__ import annotations

import os
import stat

#: The most `Request.read_bytes` reads unless told otherwise: 32 MiB, as the Rust and C# SDKs read.
MAX_READ_BYTES = 32 * 1024 * 1024
# How much of a file one read takes.
_READ_CHUNK_BYTES = 64 * 1024
_WINDOWS = os.name == "nt"
# What separates a path's segments: `\` only on Windows; elsewhere it is a character of a file's name, as Git and the
# file system treat it.
_SEPARATORS = ("/", "\\") if _WINDOWS else ("/",)


class ExtractorInputError(OSError):
    """A path of the examined revision that an extractor may not read, saying why: it leaves the repository, traverses a
    symlink, has a parent that isn't a directory, can't be accessed, or isn't one of the revision's files. `path` is the
    path the extractor gave."""

    def __init__(self, message: str, path: str) -> None:
        super().__init__(message)
        #: The path the extractor gave.
        self.path = path

    def __str__(self) -> str:
        return str(self.args[0])


def _split(path: str) -> list[str]:
    parts = [path]
    for separator in _SEPARATORS:
        parts = [piece for part in parts for piece in part.split(separator)]
    return parts


def _leaves_at_once(path: str) -> bool:
    """Whether `path` holds a NUL or starts at a root or (on Windows) a drive."""
    return "\0" in path or path.startswith(_SEPARATORS) or (_WINDOWS and len(path) > 1 and path[1] == ":")


def _outside(relative: str) -> ExtractorInputError:
    return ExtractorInputError(f"Path must stay within the repository: {relative}", relative)


def _segments(relative: str) -> list[str]:
    """The segments of the repository-relative `relative`, without `.` and empty ones, refusing one that leaves it."""
    segments = [segment for segment in _split(relative) if segment not in ("", ".")]
    if _leaves_at_once(relative) or ".." in segments:
        raise _outside(relative)
    return segments


def normalize(relative: str) -> str:
    """`relative`, a repository-relative path, as a `/`-separated one: `.` and empty segments drop, and the repository's
    root is `""`. Fails when it is rooted, holds a NUL or has a `..` segment."""
    return "/".join(_segments(relative))


def join(project: str, relative: str) -> str:
    """`relative`, a path in the project `project` (repository-relative, `""` for the repository's root), as a
    repository-relative `/`-separated path, joined lexically: `.` and empty segments drop, and each `..` climbs one
    directory, out of the project if it must, but never out of the repository."""
    if _leaves_at_once(project) or _leaves_at_once(relative):
        raise _outside(relative)
    parts: list[str] = []
    for part in _split(project) + _split(relative):
        if part in ("", "."):
            continue
        if part == "..":
            if not parts:
                raise _outside(relative)
            parts.pop()
        else:
            parts.append(part)
    return "/".join(parts)


def _entry(path: str, relative: str, allow_missing: bool) -> os.stat_result | None:
    try:
        return os.lstat(path)
    except FileNotFoundError:
        if allow_missing:
            return None
        raise ExtractorInputError(f"Cannot access extractor input {relative}", relative) from None
    except (OSError, ValueError) as error:
        raise ExtractorInputError(f"Cannot access extractor input {relative}", relative) from error


def resolve(root: str, relative: str, *, allow_final_symlink: bool = False, allow_missing: bool = False) -> str:
    """The file or directory `relative` (repository-relative) names under `root`, checked segment by segment: every
    parent is a directory, none is a symlink, and the path itself exists and isn't a symlink, unless
    `allow_final_symlink` or `allow_missing` allow it."""
    segments = _segments(relative)
    cursor = root
    for index, segment in enumerate(segments):
        cursor = os.path.join(cursor, segment)
        last = index + 1 == len(segments)
        entry = _entry(cursor, relative, allow_missing)
        if entry is None:
            continue
        if stat.S_ISLNK(entry.st_mode) and not (allow_final_symlink and last):
            raise ExtractorInputError(f"Extractor input may not traverse symlinks: {relative}", relative)
        if not last and not stat.S_ISDIR(entry.st_mode):
            raise ExtractorInputError(f"Extractor input parent must be a directory: {relative}", relative)
    return cursor


def _open_beneath(root: str, segments: list[str]) -> int:
    """A descriptor to read the file `segments` names under `root`, reached without following a symlink at any component
    below `root`: on POSIX each directory is opened relative to the one before it, with `O_NOFOLLOW`, so one swapped
    for a symlink after it was checked can't be read through. Elsewhere, the file is checked again once it is open."""
    no_follow = getattr(os, "O_NOFOLLOW", 0)
    flags = os.O_RDONLY | getattr(os, "O_BINARY", 0) | getattr(os, "O_NONBLOCK", 0)
    if no_follow and os.open in os.supports_dir_fd:
        directory = os.open(root, os.O_RDONLY | getattr(os, "O_DIRECTORY", 0))
        try:
            for segment in segments[:-1]:
                below = os.open(segment, os.O_RDONLY | os.O_DIRECTORY | no_follow, dir_fd=directory)
                os.close(directory)
                directory = below
            return os.open(segments[-1], flags | no_follow, dir_fd=directory)
        finally:
            os.close(directory)
    path = os.path.join(root, *segments)
    before = os.lstat(path)
    descriptor = os.open(path, flags)
    after = os.fstat(descriptor)
    if stat.S_ISLNK(before.st_mode) or (before.st_dev, before.st_ino) != (after.st_dev, after.st_ino):
        os.close(descriptor)
        raise OSError(f"{path} changed while it was opened")
    return descriptor


def read_beneath(root: str, relative: str, max_bytes: int = MAX_READ_BYTES) -> bytes:
    """The bytes of the regular file `relative` (repository-relative) under `root`, at most `max_bytes`, never through a
    symlink at any component below `root`, even one swapped in after the path was checked."""
    path = os.path.join(root, *_segments(relative))
    try:
        descriptor = _open_beneath(root, _segments(relative))
    except OSError as error:
        raise OSError(f"Cannot open {path}") from error
    with os.fdopen(descriptor, "rb") as file:
        if not stat.S_ISREG(os.fstat(file.fileno()).st_mode):
            raise OSError(f"Not a regular file: {path}")
        if os.fstat(file.fileno()).st_size > max_bytes:
            raise OSError(f"{path} exceeds {max_bytes} bytes")
        # Read to the end, a chunk past the bound at most: the file may grow while it is read.
        chunks = []
        size = 0
        while True:
            chunk = file.read(_READ_CHUNK_BYTES)
            if not chunk:
                return b"".join(chunks)
            chunks.append(chunk)
            size += len(chunk)
            if size > max_bytes:
                raise OSError(f"{path} exceeded {max_bytes} bytes while reading")
