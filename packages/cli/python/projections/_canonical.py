"""RFC 8785 canonical JSON, the bytes the Engine hashes, as the other SDKs write it."""

import json
import math
import re
from collections.abc import Mapping
from decimal import Decimal

from ._messages import _say

# The longest run of digits JavaScript writes before switching to exponent notation, and the most leading zeros.
_PLAIN_DIGITS = 21
_LEADING_ZEROS = 6
_SURROGATE = re.compile("[\ud800-\udfff]")


def _finite(value):
    """`value` as a float, or the shared message for a number JSON can't hold, named as JavaScript names it: an integer
    too large for a float is the infinity JavaScript reads it as."""
    try:
        number = float(value)
    except OverflowError:
        number = math.inf if value > 0 else -math.inf
    if math.isnan(number):
        named = "NaN"
    elif number == math.inf:
        named = "Infinity"
    elif number == -math.inf:
        named = "-Infinity"
    else:
        return number
    raise ValueError(_say("number_not_finite", value=named))


def _number(value):
    """A number as JavaScript's Number.prototype.toString writes it, which RFC 8785 adopts."""
    number = _finite(value)
    if number == 0:
        return "0"
    sign = "-" if number < 0 else ""
    # repr() writes the shortest digits that read back as the number, as JavaScript does.
    _, digits, exponent = Decimal(repr(abs(number))).as_tuple()
    text = "".join(map(str, digits)).rstrip("0")
    exponent += len(digits) - len(text)
    count = len(text)
    point = exponent + count
    if count <= point <= _PLAIN_DIGITS:
        return sign + text + "0" * (point - count)
    if 0 < point <= _PLAIN_DIGITS:
        return sign + text[:point] + "." + text[point:]
    if -_LEADING_ZEROS < point <= 0:
        return sign + "0." + "0" * -point + text
    power = point - 1
    mantissa = text if count == 1 else text[0] + "." + text[1:]
    return f"{sign}{mantissa}e{'+' if power >= 0 else '-'}{abs(power)}"


def _string(value):
    """A string as JSON.stringify writes it: only quotes, backslashes, control characters and lone surrogates escaped.
    A surrogate pair Python holds as two code points is the one character it encodes, as JavaScript reads it."""
    paired = value.encode("utf-16-le", "surrogatepass").decode("utf-16-le", "surrogatepass")
    written = json.dumps(paired, ensure_ascii=False)
    return _SURROGATE.sub(lambda match: f"\\u{ord(match[0]):04x}", written)


def _utf16(key):
    return key.encode("utf-16-be", "surrogatepass")


def canonical_json(value):
    """`value` as RFC 8785 canonical JSON: object keys in UTF-16 code-unit order,
    numbers and strings as JavaScript's JSON.stringify writes them, no
    whitespace. These are the bytes the Engine hashes. A number JSON can't hold
    (NaN, an infinity) is an error."""
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return _number(value)
    if isinstance(value, str):
        return _string(value)
    if isinstance(value, Mapping):
        keys = sorted(value, key=_utf16)
        return "{" + ",".join(f"{_string(key)}:{canonical_json(value[key])}" for key in keys) + "}"
    if isinstance(value, (list, tuple)):
        return "[" + ",".join(canonical_json(item) for item in value) + "]"
    raise TypeError(f"{type(value).__name__} isn't a JSON value")
