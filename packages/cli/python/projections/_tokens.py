"""Token estimates: a port of the reference estimator (packages/tokens, Rust), which
packages/schemas/fixtures/token-estimates.json holds this port to. A version's weight table decides everything an
estimate depends on, and a version never changes, so an estimate pinned to one is the same in every release."""

import json

from ._token_weights import TOKEN_WEIGHTS

# The token estimator versions this module ships, oldest first.
TOKEN_ESTIMATORS = tuple(sorted(TOKEN_WEIGHTS, key=int))

# Costs are thousandths of a token, and ranges per mille of the estimate.
_MILLI = 1000

# The tables every version has, in order; each script's table follows them, in the order of `scripts`.
_FIXED_TABLES = ("spaces", "newlines", "lower", "capitalized", "upper", "common", "prefix", "digits", "punct", "breaks", "cjk", "emoji")
_TABLE = {name: index for index, name in enumerate(_FIXED_TABLES)}
_NAMED_CLASSES = {"digit", "blank", "newline", "punct", "cjk", "emoji"}

_estimators = {}


def _estimator(version):
    """A version's weight table, read the first time it is used. A character class is a fixed name, or the index of a
    letter's script in the table's `scripts`."""
    if version in _estimators:
        return _estimators[version]
    if not isinstance(version, str) or version not in TOKEN_WEIGHTS:
        raise ValueError(f"unknown token estimator {json.dumps(version)}; expected one of {', '.join(TOKEN_ESTIMATORS)}")
    table = json.loads(TOKEN_WEIGHTS[version])
    scripts = table["scripts"]
    names = list(_FIXED_TABLES) + scripts
    families = {}
    for name, column in table["families"].items():
        families[name] = {
            "name": name,
            "range": column.get("range"),
            "spans": column.get("spans"),
            "costs": [column["tables"][t] for t in names],
        }
    parsed = {
        "version": version,
        "scripts": scripts,
        "other": scripts.index("other"),
        "ranges": [(int(first, 16), int(last, 16), c if c in _NAMED_CLASSES else scripts.index(c)) for first, last, c in table["classes"]],
        "common": set(w for w in table["common"].split(" ") if w),
        "default": table["default"],
        "families": families,
    }
    _estimators[version] = parsed
    return parsed


def _ascii_class(c):
    if "A" <= c <= "Z":
        return "upper"
    if "a" <= c <= "z":
        return "lower"
    if "0" <= c <= "9":
        return "digit"
    if c == " ":
        return "space"
    if c in "\n\r":
        return "newline"
    if c in "\t\v\f":
        return "blank"
    return "punct"


def _classify(c, table):
    """A character's class: ASCII by its rules, anything else by the range holding it, else the `other` script."""
    code = ord(c)
    if code < 0x80:
        return _ascii_class(c)
    ranges = table["ranges"]
    low, high = 0, len(ranges)
    while low < high:
        middle = (low + high) // 2
        if ranges[middle][1] < code:
            low = middle + 1
        else:
            high = middle
    if low < len(ranges) and ranges[low][0] <= code:
        return ranges[low][2]
    return table["other"]


def _is_letter(c):
    return c in ("upper", "lower") or isinstance(c, int)


def _is_whitespace(c):
    return c in ("space", "blank", "newline")


def _joins(blank, following):
    """Whether a blank joins the piece after it, as o200k's pattern joins it: a space joins a word, punctuation, CJK or
    emoji (digits take none), and any other blank, such as a tab, joins a word as its prefix."""
    if blank == "space":
        return _is_letter(following) or following in ("punct", "cjk", "emoji")
    return blank == "blank" and _is_letter(following)


def _run_table(c):
    return _TABLE[{"digit": "digits", "cjk": "cjk", "emoji": "emoji"}.get(c, "punct")]


def _word_terms(uppers, lowers):
    """A word's ASCII letters by its shape: lowercase, uppercase, capitalized, or an uppercase run before a capitalized
    word (`HTTPServer` costs as `HTTP` and `Server`)."""
    if uppers == 0:
        return [(_TABLE["lower"], lowers)]
    if lowers == 0:
        return [(_TABLE["upper"], uppers)]
    if uppers == 1:
        return [(_TABLE["capitalized"], 1 + lowers)]
    return [(_TABLE["upper"], uppers - 1), (_TABLE["capitalized"], 1 + lowers)]


def _split(text, table):
    """The pieces the reference pre-tokenizer makes (packages/tokens/src/pieces.rs): [(text, [(table, length), …])]."""
    classes = [_classify(c, table) for c in text]
    pieces = []

    def run(start, belongs):
        end = start
        while end < len(classes) and belongs(classes[end]):
            end += 1
        return end

    def emit(start, end, terms):
        pieces.append((text[start:end], [(t, n) for t, n in terms if n > 0]))

    def run_piece(origin, start):
        c = classes[start]
        end = run(start, lambda other: other == c)
        breaks_end = run(end, lambda other: other == "newline") if c == "punct" else end
        emit(origin, breaks_end, [(_run_table(c), end - start), (_TABLE["breaks"], breaks_end - end)])
        return breaks_end

    def word(origin, start, prefixed):
        is_lower = lambda c: c == "lower" or isinstance(c, int)  # noqa: E731
        uppers_end = run(start, lambda c: c == "upper")
        end = run(uppers_end, is_lower) if uppers_end < len(classes) and is_lower(classes[uppers_end]) else uppers_end
        terms = [(_TABLE["prefix"], 1)] if prefixed else []
        scripts = [c for c in classes[start:end] if isinstance(c, int)]
        if text[start:end] in table["common"]:
            terms.append((_TABLE["common"], 1))
        elif scripts:
            terms.append((len(_FIXED_TABLES) + max(scripts), end - start))
        else:
            terms.extend(_word_terms(uppers_end - start, end - uppers_end))
        emit(origin, end, terms)
        return end

    def whitespace(start):
        end = run(start, _is_whitespace)
        breaks = [i for i in range(start, end) if classes[i] == "newline"]
        if breaks:
            emit(start, breaks[-1] + 1, [(_TABLE["newlines"], breaks[-1] + 1 - start)])
            return breaks[-1] + 1
        last = end - 1
        following = classes[end] if end < len(classes) else None
        if following is None or not _joins(classes[last], following):
            emit(start, end, [(_TABLE["spaces"], end - start)])
            return end
        if last > start:
            emit(start, last, [(_TABLE["spaces"], last - start)])
        return word(last, end, classes[last] == "blank") if _is_letter(following) else run_piece(last, end)

    index = 0
    while index < len(classes):
        c = classes[index]
        if _is_whitespace(c):
            index = whitespace(index)
        elif _is_letter(c):
            index = word(index, index, False)
        elif c == "punct" and index + 1 < len(classes) and _is_letter(classes[index + 1]):
            index = word(index, index + 1, True)
        else:
            index = run_piece(index, index)
    return pieces


def _cost(costs, length):
    lengths = costs["lengths"]
    if length == 0:
        return 0
    if length <= len(lengths):
        return lengths[length - 1]
    return lengths[-1] + costs["beyond"] * (length - len(lengths))


def _rounded(pieces, family, empty):
    milli = sum(_cost(family["costs"][t], n) for _, terms in pieces for t, n in terms)
    return 0 if empty else max(1, (milli + _MILLI // 2) // _MILLI)


def _scaled(estimate, bounds):
    low = max(estimate * bounds["low"] // _MILLI, min(estimate, 1))
    return low, -(-estimate * bounds["high"] // _MILLI)


def estimate_tokens(text, *, estimator, family=None):
    """Estimates how many tokens a language model counts in `text`, with estimator version `estimator` (and `family`,
    or the version's default): `{"estimate", "low", "high", "estimator", "family"}`, the estimate, the range a real
    count is expected to fall in, and what made it. The version is never implicit, so an estimate is the same in every
    release; `request.estimate_tokens()` takes it from the definition's `tokens`."""
    table = _estimator(estimator)
    name = table["default"] if family is None else family
    column = table["families"].get(name)
    if column is None:
        known = ", ".join(sorted(table["families"]))
        raise ValueError(f"unknown token family {json.dumps(name)} in estimator {estimator}; expected one of {known}")
    pieces = _split(text, table)
    estimate = _rounded(pieces, column, text == "")
    if column["range"]:
        low, high = _scaled(estimate, column["range"])
    else:
        ends = [_scaled(_rounded(pieces, table["families"][f], text == ""), table["families"][f]["range"]) for f in column["spans"]]
        low, high = min(e[0] for e in ends), max(e[1] for e in ends)
    return {"estimate": estimate, "low": low, "high": high, "estimator": estimator, "family": name}


def _token_pieces(text, version):
    """The pieces a version's pre-tokenizer splits `text` into, each `[text, [[table, length], …]]`: the shared cases'."""
    table = _estimator(version)
    names = list(_FIXED_TABLES) + table["scripts"]
    return [[piece, [[names[t], n] for t, n in terms]] for piece, terms in _split(text, table)]
