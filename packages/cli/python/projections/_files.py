"""The revision's files when the runner gave no listing, and the listing it gave."""

import json
import os
import subprocess

from ._launch import _run
from ._messages import _say
from ._objects import _GIT_PURPOSE, _git_program


def _listed_before(file):
    """The revision's own files the runner listed in `file` (`repository.files.file`): a JSON array of paths."""
    with open(file, encoding="utf-8") as listing:
        names = json.load(listing)
    if not isinstance(names, list) or not all(isinstance(name, str) for name in names):
        raise RuntimeError(_say("file_list_not_paths", file=file))
    return names


def _walk(directory, prefix=""):
    """Files and symlinks under `directory`, `/`-separated and relative to it, without following symlinked directories."""
    names = []
    with os.scandir(directory) as entries:
        for entry in entries:
            name = prefix + entry.name
            if entry.is_dir(follow_symlinks=False):
                names.extend(_walk(entry.path, name + "/"))
            elif entry.is_file(follow_symlinks=False) or entry.is_symlink():
                names.append(name)
    return names


def _listed(directory):
    """What Git lists in the checkout directory `directory`, relative to it: tracked files and untracked ones it doesn't ignore."""
    output = _run(
        [_git_program(), "-c", "core.fsmonitor=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        _GIT_PURPOSE,
        cwd=directory,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        check=True,
    ).stdout.decode("utf-8", "surrogateescape")
    # A tracked file deleted from the working tree is listed too, and a nested repository as `name/`.
    return [
        name
        for name in output.split("\0")
        if name and not name.endswith("/") and os.path.lexists(os.path.join(directory, name))
        and (os.path.islink(os.path.join(directory, name)) or os.path.isfile(os.path.join(directory, name)))
    ]
