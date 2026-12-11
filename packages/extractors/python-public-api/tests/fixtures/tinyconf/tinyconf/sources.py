"""Where settings come from."""

import os
import typing as t

__all__ = ["env_source", "file_source"]


def env_source(prefix: str = "APP_", *, environ: t.Mapping[str, str] = os.environ) -> dict:
    return {}


def file_source(*paths: str) -> dict:
    return {}


def debug_dump() -> None:
    """Not in `__all__`, so not part of the API."""
