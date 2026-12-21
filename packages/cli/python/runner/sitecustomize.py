"""The runner's fallback for the `projections` module (packages/cli/src/python.rs): what a custom extractor imports when
its project has no SDK installed. Not part of the package.

The runner puts this file's directory on a custom extractor's PYTHONPATH, so Python imports it as it starts, after
`site` has put the installed packages (a virtual environment's, the user's, the system's) on `sys.path`. It adds an
import hook that serves `projections` from the copy bundled with the CLI (`bundled/`, beside it) only when nothing on
`sys.path` provides the package: the SDK the extractor's project installed, the version it pins, always comes first.
When the bundled copy is imported, the hook says so on stderr as the extractor exits, last, where the runner, which keeps
stderr's end, finds it and records it among the extraction's limitations. Then it runs the `sitecustomize` this one
hides, if any, as Python would have.
"""

import atexit
import importlib.machinery
import importlib.util
import os
import sys

_NAME = "projections"
_HERE = os.path.normcase(os.path.dirname(os.path.abspath(__file__)))
_BUNDLED = os.path.join(_HERE, "bundled")
# On a line of its own, whatever the extractor last wrote: FALLBACK in packages/cli/src/python.rs.
_NOTICE = "\nwarning: No githubnext-projections is installed for this extractor, so it ran with the copy bundled with the Projections CLI. Install the SDK in its project to pin the version it runs with.\n"  # noqa: E501


def _notice():
    try:
        sys.stderr.write(_NOTICE)
        sys.stderr.flush()
    except Exception:  # noqa: BLE001, S110 - a closed stderr has no log to tell
        pass


class _Fallback:
    """Finds `projections` in the bundled copy when nothing on `sys.path` provides it as a module or a regular package.
    A namespace package doesn't count: a directory named `projections` on the path, such as the `.github/projections`
    of definitions beside an extractor in `.github`, holds no SDK."""

    @classmethod
    def find_spec(cls, name, path=None, target=None):
        if name != _NAME or path is not None:
            return None
        installed = importlib.machinery.PathFinder.find_spec(name, sys.path)
        if installed is not None and installed.origin is not None:
            return None
        spec = importlib.machinery.PathFinder.find_spec(name, [_BUNDLED])
        if spec is not None:
            atexit.register(_notice)
        return spec


def _here(entry):
    return isinstance(entry, str) and os.path.normcase(os.path.abspath(entry or os.curdir)) == _HERE


def _hidden_sitecustomize():
    """Runs the `sitecustomize` later on `sys.path` that this one hides, as `site` would have."""
    spec = importlib.machinery.PathFinder.find_spec(__name__, [entry for entry in sys.path if not _here(entry)])
    if spec is None or spec.origin is None or spec.loader is None:
        return
    module = importlib.util.module_from_spec(spec)
    sys.modules[__name__] = module
    spec.loader.exec_module(module)


sys.meta_path.insert(0, _Fallback)
_hidden_sitecustomize()
