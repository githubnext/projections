"""Reading what an exception says, for a failure's summary (_report.py), whatever its `__str__` does."""


def _message_of(error):
    """What an exception says, or nothing when its `__str__` itself fails: the report is still written. A lone surrogate
    (a POSIX file name's undecodable byte) is escape text, since the report must encode as UTF-8."""
    try:
        return str(error).encode("utf-8", "backslashreplace").decode("utf-8").strip()
    except BaseException:  # noqa: BLE001 - any failure to say it leaves the shared words
        return ""
