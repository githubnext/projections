"""Ledgerkit: double-entry bookkeeping without the spreadsheet."""

from __future__ import annotations

from . import formats
from ._core import Ledger as Ledger
from ._core import merge, open_ledger
from .entries import Amount, Entry, Kind
from .errors import *

__version__ = "1.4.0"

DEFAULT_CURRENCY: str = "USD"
MAX_ENTRIES = 5_000
