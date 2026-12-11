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

    def __init__(self, name: str, /, *, strict: bool = False) -> None:
        self.name = name
        self.strict = strict
        self._entries: list[Entry] = []

    @t.overload
    def post(self, entry: Entry) -> None: ...

    @t.overload
    def post(self, amount: Amount, memo: str = ...) -> None: ...

    def post(self, *args, **kwargs):
        self._entries.append(args[0])

    @property
    def balance(self) -> Amount:
        return sum(entry.amount for entry in self._entries)

    @property
    def label(self) -> str:
        return self.name

    @label.setter
    def label(self, value: str) -> None:
        self.name = value

    @classmethod
    def from_rows(cls, rows: t.Iterable[t.Tuple[str, int]]) -> Ledger:
        return cls("imported")

    @staticmethod
    def version() -> str:
        return "2"

    async def sync(self, *, timeout: float | None = None) -> int:
        return len(self._entries)

    def __len__(self) -> int:
        return len(self._entries)

    def _rebalance(self) -> None:
        pass


def open_ledger(path: str, mode: t.Literal["r", "w"] = "r", *readers: str, **options: t.Any) -> Ledger:
    """Opens the ledger stored at `path`."""
    return Ledger(path)


def _checksum(ledger: Ledger) -> int:
    return 0
