"""Small, typed configuration loading."""

import typing as t

from . import sources
from ._loader import Loader, Settings, SettingsDict, Source, load
from .sources import *

__all__ = ["load", "Loader", "Settings", "SettingsDict", "Source", "MISSING", "sources", "TOMLDecodeError"]
__all__ += sources.__all__

MISSING: t.Final = object()

if t.TYPE_CHECKING:
    from ._vendor.toml import TOMLDecodeError
else:
    TOMLDecodeError = ValueError
