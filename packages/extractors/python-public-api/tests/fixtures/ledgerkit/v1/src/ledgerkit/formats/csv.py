from __future__ import annotations

import typing as t

if t.TYPE_CHECKING:
    from .._core import Ledger


def to_csv(ledger: Ledger, *, delimiter: str = ",", header: bool = True) -> str:
    return ""
