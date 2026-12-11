"""What can go wrong."""


class LedgerError(Exception):
    """The base of every ledgerkit error."""


class UnbalancedError(LedgerError):
    def __init__(self, difference: int) -> None:
        super().__init__(difference)
        self.difference = difference
