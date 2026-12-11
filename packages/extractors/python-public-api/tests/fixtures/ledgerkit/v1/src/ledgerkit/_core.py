"""The ledger itself. Private: users import it from `ledgerkit`."""

from __future__ import annotations

import typing as t

from .entries import Amount, Entry


class _Closable:
    """Shared by every ledger; not part of the API, so its members are shown on its subclasses."""

    def close(self) -> None:
        self._closed = True

    @property
    def closed(self) -> bool:
        return getattr(self, "_closed", False)


class Ledger(_Closable):
    """An append-only list of entries that always balances."""

    currency: t.ClassVar[str] = "USD"

    def __init__(self, name: str) -> None:
        self.name = name
        self._entries: list[Entry] = []

    def post(self, entry: Entry) -> None:
        self._entries.append(entry)

    @property
    def balance(self) -> Amount:
        return sum(entry.amount for entry in self._entries)

    @property
    def label(self) -> str:
        return self.name

    @classmethod
    def from_rows(cls, rows: t.Iterable[t.Tuple[str, int]]) -> Ledger:
        return cls("imported")

    @staticmethod
    def version() -> str:
        return "2"

    def __len__(self) -> int:
        return len(self._entries)

    def _rebalance(self) -> None:
        pass


def open_ledger(path: str, mode: str = "r") -> Ledger:
    """Opens the ledger stored at `path`."""
    return Ledger(path)


def merge(first: Ledger, second: Ledger) -> Ledger:
    """Combines two ledgers into a new one."""
    return Ledger(first.name)


def _checksum(ledger: Ledger) -> int:
    return 0
