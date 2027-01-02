"""Paths in the examined revision (the paths-and-processes tier, docs/contracts/extractors.md#conformance): repository-
relative paths that never leave the repository, and files read without following a symlink, only when they are the
revision's own. As the Rust SDK's `paths` and the C# SDK's `RepositoryPaths` do."""

from __future__ import annotations

import os
import stat

from ._messages import _say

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
    """Whether `path` holds a NUL or starts at a root, or on Windows holds a `:` anywhere: a drive, which `os.path.join`
    starts again from wherever it is, or an alternate data stream."""
    return "\0" in path or path.startswith(_SEPARATORS) or (_WINDOWS and ":" in path)


# Windows' attribute of a symlink, a junction or any other reparse point (FILE_ATTRIBUTE_REPARSE_POINT).
_REPARSE_POINT = 0x400


def _is_link(entry: os.stat_result) -> bool:
    """Whether `entry`, as `lstat` or `fstat` saw it, is a symlink, or on Windows any reparse point: a junction is
    reported as a directory, but reaches another one as a symlink does."""
    return stat.S_ISLNK(entry.st_mode) or bool(getattr(entry, "st_file_attributes", 0) & _REPARSE_POINT)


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


def declared(path: str) -> None:
    """Fails, with the shared words saying to use `/`, when `path`, a path as a definition declares it (an input, a
    subject anchor or a glob anchor), holds a `\\`. A declared path has `/` as its only separator on every system, so a
    `\\` is refused rather than read as a separator on Windows and a file-name character elsewhere. A file the revision
    lists may still hold one in its name where the system allows it, as the Rust SDK's `declared` has it."""
    if "\\" in path:
        raise ValueError(_say("path_backslash", path=path))


def has_dot_steps(pattern: str) -> bool:
    """Whether `pattern` has a `.` or `..` step, which a declared path and a glob anchor resolve by their text."""
    return any(step in (".", "..") for step in pattern.split("/"))


def lexical(pattern: str) -> str:
    """`pattern`, a path or glob in the project, with its `.` and empty steps dropped and each `..` resolved against the
    step before it, by their text alone; the `..` steps that climb out of the project stay at its start."""
    steps: list[str] = []
    for step in pattern.split("/"):
        if step in ("", "."):
            continue
        if step == ".." and steps and steps[-1] != "..":
            steps.pop()
        else:
            steps.append(step)
    return "/".join(steps)


def _entry(path: str, relative: str, given: str, allow_missing: bool) -> os.stat_result | None:
    try:
        return os.lstat(path)
    except FileNotFoundError:
        if allow_missing:
            return None
        raise ExtractorInputError(f"Cannot access extractor input {relative}", given) from None
    except (OSError, ValueError) as error:
        raise ExtractorInputError(f"Cannot access extractor input {relative}", given) from error


def resolve(
    root: str, relative: str, *, allow_final_symlink: bool = False, allow_missing: bool = False, given: str | None = None
) -> str:
    """The file or directory `relative` (repository-relative) names under `root`, checked segment by segment: every
    parent is a directory, none is a symlink (on Windows, any reparse point, a junction among them), and the path
    itself exists and isn't one, unless `allow_final_symlink` or `allow_missing` allow it. An error's `path` is
    `given`, the path as the extractor gave it, when it differs from `relative`."""
    given = relative if given is None else given
    segments = _segments(relative)
    if not segments:
        # The repository's root itself: it exists, as a directory, unless that may be missing.
        entry = _entry(root, relative, given, allow_missing)
        if entry is not None and not stat.S_ISDIR(os.stat(root).st_mode):
            raise ExtractorInputError(f"Cannot access extractor input {relative}", given)
        return root
    cursor = root
    for index, segment in enumerate(segments):
        cursor = os.path.join(cursor, segment)
        last = index + 1 == len(segments)
        entry = _entry(cursor, relative, given, allow_missing)
        if entry is None:
            continue
        if _is_link(entry) and not (allow_final_symlink and last):
            raise ExtractorInputError(f"Extractor input may not traverse symlinks: {relative}", given)
        if not last and not stat.S_ISDIR(entry.st_mode):
            raise ExtractorInputError(f"Extractor input parent must be a directory: {relative}", given)
    return cursor


def _open_beneath_posix(root: str, segments: list[str], flags: int) -> int:
    """Each directory opened relative to the one before it with `O_NOFOLLOW`, then the file: none swapped for a symlink
    after it was checked is followed."""
    no_follow = os.O_NOFOLLOW
    directory = os.open(root, os.O_RDONLY | getattr(os, "O_DIRECTORY", 0))
    try:
        for segment in segments[:-1]:
            below = os.open(segment, os.O_RDONLY | getattr(os, "O_DIRECTORY", 0) | no_follow, dir_fd=directory)
            os.close(directory)
            directory = below
        return os.open(segments[-1], flags | no_follow, dir_fd=directory)
    finally:
        os.close(directory)


def _open_beneath_windows(root: str, segments: list[str]) -> int:
    """Each component opened relative to the handle of the directory before it (`NtCreateFile` with a root directory),
    as itself, never a reparse point's target, and checked through its own handle: a directory that becomes a junction
    after it was checked is never traversed, as the name looked up is always the next one, in the directory already
    open. The file is opened so too, so a reparse point or a directory in its place is refused as no regular file."""
    import ctypes
    import msvcrt
    from ctypes import wintypes

    class UnicodeString(ctypes.Structure):
        _fields_ = [("Length", wintypes.USHORT), ("MaximumLength", wintypes.USHORT), ("Buffer", wintypes.LPWSTR)]

    class ObjectAttributes(ctypes.Structure):
        _fields_ = [
            ("Length", wintypes.ULONG),
            ("RootDirectory", wintypes.HANDLE),
            ("ObjectName", ctypes.POINTER(UnicodeString)),
            ("Attributes", wintypes.ULONG),
            ("SecurityDescriptor", wintypes.LPVOID),
            ("SecurityQualityOfService", wintypes.LPVOID),
        ]

    class IoStatusBlock(ctypes.Structure):
        _fields_ = [("Status", ctypes.c_void_p), ("Information", ctypes.c_size_t)]

    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    ntdll = ctypes.WinDLL("ntdll")
    create_file = kernel32.CreateFileW
    create_file.argtypes = [
        wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE
    ]
    create_file.restype = wintypes.HANDLE
    nt_create_file = ntdll.NtCreateFile
    nt_create_file.argtypes = [
        ctypes.POINTER(wintypes.HANDLE),
        wintypes.ULONG,
        ctypes.POINTER(ObjectAttributes),
        ctypes.POINTER(IoStatusBlock),
        ctypes.c_void_p,
        wintypes.ULONG,
        wintypes.ULONG,
        wintypes.ULONG,
        wintypes.ULONG,
        ctypes.c_void_p,
        wintypes.ULONG,
    ]
    nt_create_file.restype = ctypes.c_long
    ntdll.RtlNtStatusToDosError.argtypes = [ctypes.c_long]
    ntdll.RtlNtStatusToDosError.restype = wintypes.ULONG
    kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
    generic_read, list_directory, read_attributes, synchronize = 0x80000000, 0x1, 0x80, 0x100000
    # Others may read and write, never delete or rename, while a handle is held.
    share = 0x1 | 0x2
    open_existing, backup_semantics = 3, 0x02000000
    file_open, case_insensitive = 1, 0x40
    directory_file, synchronous, open_reparse_point = 0x1, 0x20, 0x00200000

    def descriptor(handle: int) -> int:
        try:
            return msvcrt.open_osfhandle(handle, os.O_RDONLY | os.O_BINARY)
        except BaseException:
            kernel32.CloseHandle(handle)
            raise

    def beneath(parent: int, name: str, access: int, options: int) -> int:
        buffer = ctypes.create_unicode_buffer(name)
        length = len(name) * ctypes.sizeof(ctypes.c_wchar)
        named = UnicodeString(length, length + ctypes.sizeof(ctypes.c_wchar), ctypes.cast(buffer, wintypes.LPWSTR))
        attributes = ObjectAttributes(ctypes.sizeof(ObjectAttributes), parent, ctypes.pointer(named), case_insensitive, None, None)
        handle = wintypes.HANDLE()
        status = nt_create_file(
            ctypes.byref(handle),
            access | synchronize,
            ctypes.byref(attributes),
            ctypes.byref(IoStatusBlock()),
            None,
            0,
            share,
            file_open,
            options | synchronous | open_reparse_point,
            None,
            0,
        )
        if status < 0:
            raise ctypes.WinError(ntdll.RtlNtStatusToDosError(status))
        return descriptor(handle.value)

    top = create_file(root, list_directory | read_attributes, share, None, open_existing, backup_semantics, None)
    if top in (None, wintypes.HANDLE(-1).value):
        raise ctypes.WinError(ctypes.get_last_error())
    held = [descriptor(top)]
    try:
        for segment in segments[:-1]:
            held.append(beneath(msvcrt.get_osfhandle(held[-1]), segment, list_directory | read_attributes, directory_file))
            entry = os.fstat(held[-1])
            if _is_link(entry) or not stat.S_ISDIR(entry.st_mode):
                raise OSError(f"{segment} is not a directory reached without a reparse point")
        return beneath(msvcrt.get_osfhandle(held[-1]), segments[-1], generic_read | read_attributes, 0)
    finally:
        for each in held:
            os.close(each)


def _open_beneath(root: str, segments: list[str]) -> int:
    """A descriptor to read the file `segments` names under `root`, reached without following a symlink at any component
    below `root`, even one swapped in after the path was checked: on POSIX through `openat` with `O_NOFOLLOW`, on
    Windows through `NtCreateFile` relative to each directory's handle. Refused elsewhere, which has no safe way to open
    it."""
    flags = os.O_RDONLY | getattr(os, "O_NONBLOCK", 0)
    if _WINDOWS:
        return _open_beneath_windows(root, segments)
    if hasattr(os, "O_NOFOLLOW") and os.open in os.supports_dir_fd:
        return _open_beneath_posix(root, segments, flags)
    raise OSError("This platform can't open a file without following symlinks")


def read_beneath(root: str, relative: str, max_bytes: int = MAX_READ_BYTES) -> bytes:
    """The bytes of the regular file `relative` (repository-relative) under `root`, at most `max_bytes`, never through a
    symlink at any component below `root`, even one swapped in after the path was checked."""
    segments = _segments(relative)
    path = os.path.join(root, *segments)
    try:
        descriptor = _open_beneath(root, segments)
    except OSError as error:
        raise OSError(f"Cannot open {path}") from error
    try:
        opened = os.fstat(descriptor)
        if _is_link(opened) or not stat.S_ISREG(opened.st_mode):
            raise OSError(f"Not a regular file: {path}")
        if opened.st_size > max_bytes:
            raise OSError(f"{path} exceeds {max_bytes} bytes")
        # Read to the end, a chunk past the bound at most: the file may grow while it is read.
        chunks = []
        size = 0
        while True:
            chunk = os.read(descriptor, _READ_CHUNK_BYTES)
            if not chunk:
                return b"".join(chunks)
            chunks.append(chunk)
            size += len(chunk)
            if size > max_bytes:
                raise OSError(f"{path} exceeded {max_bytes} bytes while reading")
    finally:
        os.close(descriptor)
