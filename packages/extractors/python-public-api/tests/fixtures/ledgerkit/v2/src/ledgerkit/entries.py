"""Entries and amounts."""

from __future__ import annotations

import typing as t
from dataclasses import KW_ONLY, dataclass, field
from enum import Enum

__all__ = ["Amount", "Entry", "EntryId", "Kind"]

Amount: t.TypeAlias = int
EntryId = t.NewType("EntryId", str)


class Kind(Enum):
    DEBIT = "debit"
    CREDIT = "credit"
    TRANSFER = "transfer"


@dataclass(frozen=True)
class Entry:
    """One movement of money between accounts."""

    account: str
    amount: Amount
    kind: Kind = Kind.DEBIT
    _: KW_ONLY
    tags: list[str] = field(default_factory=list)
    memo: str | None = None
    sequence: int = field(default=0, init=False)

    def reversed(self) -> Entry:
        return Entry(self.account, -self.amount, self.kind)


def unlisted() -> None:
    """Public by its name, but `__all__` leaves it out."""
