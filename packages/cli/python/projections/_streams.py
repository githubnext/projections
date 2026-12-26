"""The extractor's standard streams, as it writes to them."""

import sys


def _lf_output():
    r"""Has stdout and stderr write each line ending as `\n`, on every platform: an extractor's text stream on Windows
    would write `\r\n`, so what it writes, its log on stderr included, would differ from the same extractor's elsewhere.
    Reading the request from stdin calls it. A stream something replaced with one that can't be reconfigured is left as
    it is."""
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is None:
            continue
        try:
            reconfigure(newline="\n")
        except (ValueError, OSError):
            continue
