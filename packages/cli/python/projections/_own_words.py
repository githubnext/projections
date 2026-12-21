"""What a failure's summary keeps of a message when messages are shared (_report.py): its own words, never its cause's
message it repeats, nor a failed tool's whole message, which ends with what the tool wrote."""

# Unicode's White_Space characters, where a summary may be cut: what ends a URL in running text for the runner's
# credential redaction (Rust's `char::is_whitespace`). `str.isspace` also takes the information separators U+001C to
# U+001F, which can be inside a URL's password.
_WHITE_SPACE = frozenset(
    "\t\n\v\f\r \x85\xa0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a"
    "\u2028\u2029\u202f\u205f\u3000"
)


# What may separate a message's own words from its cause's message it repeats, besides white space.
_SEPARATORS = ":;,-"


def _without_repeat(message, said):
    """`message` without `said`, its cause's message, when it ends with it whole, after nothing or a separator (white
    space, `:`, `;`, `,` or `-`): the chain says it next. What's left loses its trailing separators. Words that only end as
    the cause's message does are the author's own."""
    if not said or not message.endswith(said):
        return message
    before = message[: -len(said)]
    if before and not (before[-1] in _WHITE_SPACE or before[-1] in _SEPARATORS):
        return message
    return before.rstrip(_SEPARATORS + "".join(_WHITE_SPACE))


def _without_tool(message, whole):
    """`message` without `whole`, a failed tool's whole message: cut back to where it starts, at the message's start or
    after `: ` or `(`, wherever it does, then without trailing separators. A message that quotes only part of what the
    tool wrote is the author's own text."""
    at = message.find(whole) if whole else -1
    while at >= 0:
        before = message[:at]
        if not before or before.endswith((": ", "(")):
            return before.rstrip(_SEPARATORS + "(" + "".join(_WHITE_SPACE))
        at = message.find(whole, at + 1)
    return message


def _own_words(messages, last=""):
    """`messages`, outermost first, each without the next's when it ends with it whole (`_without_repeat`: the chain
    says it next, as `raise X(str(error)) from error` or `raise X(f"failed - {error}") from error` repeat it), the last
    without `last`'s; those left with nothing are left out. `last` itself never is one of them."""
    own = []
    for index, message in enumerate(messages):
        said = messages[index + 1] if index + 1 < len(messages) else last
        message = _without_repeat(message, said)
        if message:
            own.append(message)
    return own
