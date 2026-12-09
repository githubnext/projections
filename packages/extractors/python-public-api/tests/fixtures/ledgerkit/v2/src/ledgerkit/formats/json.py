from __future__ import annotations

import typing as t


class JSONOptions(t.TypedDict, total=False):
    indent: int
    sort_keys: bool
    encoding: t.Required[str]


def to_json(ledger: t.Any, options: JSONOptions | None = None) -> str:
    return "{}"
