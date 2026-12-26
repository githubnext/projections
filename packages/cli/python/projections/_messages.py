"""How the module names values in its messages."""

import json
import re
from collections.abc import Mapping

from ._contract import MESSAGES


def _say(message, /, **values):
    """The shared message `message` (the SDK contract's name for it, in snake_case), each of its `{placeholder}`s filled
    from `values`, which may be named `name` or `message` too."""
    return re.sub(r"\{([a-zA-Z]+)\}", lambda match: str(values[match[1]]) if match[1] in values else match[0], MESSAGES[message])


# Messages name values in JSON's terms, as the JavaScript helpers' do (packages/schemas/fixtures/sdk/protocol.json).
def _quoted(value):
    try:
        return json.dumps(value, ensure_ascii=False)
    except (TypeError, ValueError):
        return repr(value)


def _described(value):
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "a boolean"
    if isinstance(value, (int, float)):
        return "a number"
    if isinstance(value, str):
        return "a string"
    if isinstance(value, (list, tuple)):
        return "an array"
    if isinstance(value, Mapping):
        return "an object"
    return _article(type(value).__name__)


def _article(noun):
    return f"an {noun}" if noun[:1].lower() in tuple("aeiou") else f"a {noun}"
