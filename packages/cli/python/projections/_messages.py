"""How the module names values in its messages."""

import json
from collections.abc import Mapping


# Messages name values in JSON's terms, as the JavaScript helpers' do (packages/schemas/fixtures/extractor-helpers.json).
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
