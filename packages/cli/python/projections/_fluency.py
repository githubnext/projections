"""An extraction's fluency (docs/contracts/fluency.md): the level it states for each schema and vocabulary it follows
that has facts, and the facts of those levels its stages didn't record, from the fact table every SDK shares."""

from __future__ import annotations

import json
from collections.abc import Iterable, Sequence
from typing import Any

from ._contract import FACTS
from ._extraction import _sort_key
from ._messages import _say


def _by_path(path: Sequence[str]) -> tuple[bytes, ...]:
    # Key by key, by UTF-16 code units, as the Engine orders paths; a path before those it is a prefix of.
    return tuple(_sort_key(key) for key in path)


def _path(given: Any) -> Any:
    """`given` as the facts table holds a path, a tuple of keys, when it is a sequence other than a string; else as it
    is, naming no fact."""
    return tuple(given) if isinstance(given, Sequence) and not isinstance(given, (str, bytes)) else given


def fluency(schema: str, vocabularies: Iterable[str] = (), recorded: Iterable[Sequence[str]] = ()) -> dict[str, Any]:
    """The `fluency` and `unrecorded` an extraction of `schema`, following `vocabularies`, states when its stages
    recorded the facts at `recorded` (`Context.recorded`, the facts of the stages that ran): the current level of the
    schema and each vocabulary with facts, and every fact of them not recorded, in order of path. Pass it to
    `result(**fluency(...))`. An empty dict when none has facts. Raises `ValueError` when a recorded path names no fact
    of them, which a typo would."""
    owners = [schema, *vocabularies]
    known = [(owner, since, path) for owner, since, path in FACTS if owner in owners]
    paths = {path for _, _, path in known}
    written = [_path(given) for given in recorded]
    for path in written:
        if path not in paths:
            fact = json.dumps(list(path) if isinstance(path, tuple) else path, ensure_ascii=False, separators=(",", ":"))
            raise ValueError(_say("fact_unknown", fact=fact, schema=schema))
    levels: dict[str, int] = {}
    for owner, since, _ in known:
        levels[owner] = max(levels.get(owner, 0), since)
    if not levels:
        return {}
    unrecorded = sorted(paths - set(written), key=_by_path)
    if not unrecorded:
        return {"fluency": levels}
    return {"fluency": levels, "unrecorded": [list(path) for path in unrecorded]}
