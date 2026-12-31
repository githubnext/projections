"""A failure's summary as messages of the extractor SDKs' English catalog
(.decisions/0119-producer-words-are-a-catalog-beside-it.md): each an ID of packages/extractors/sdk/messages/en.json and
its arguments, which every SDK emits alike for the same failure, beside the summary's English, which this SDK writes as
it always has: it formats no catalog (.decisions/0111-extractor-sdks-language-alone-and-idiomatic.md)."""

# An extractor that ended with an error the SDK has no other words for, and with the error's class (`type`).
EXTRACTOR_FAILED = "sdk.extractor-failed"
EXTRACTOR_FAILED_WITH_TYPE = "sdk.extractor-failed-with-type"
# What the extractor was doing when a tool `Request.run` ran failed, in its author's words (`purpose`).
PURPOSE_FAILED = "sdk.purpose-failed"
# A stage of a pipeline that failed (`stage`, its name quoted as the summary quotes it), and with the error's class.
STAGE_FAILED = "sdk.stage-failed"
STAGE_FAILED_WITH_TYPE = "sdk.stage-failed-with-type"
# A tool `Request.run` ran that didn't start, exited with an exit code other than 0, or that a signal stopped (`by` says
# whether by its name or its number).
TOOL_NOT_STARTED = "sdk.tool-not-started"
TOOL_EXITED = "sdk.tool-exited"
TOOL_STOPPED = "sdk.tool-stopped"
# A tool whose stdout isn't UTF-8.
TOOL_STDOUT_NOT_UTF8 = "sdk.tool-stdout-not-utf8"
# A tool that wrote more to stdout than it was allowed: `over` says which limit, and `setting` which setting raises it.
TOOL_OUTPUT_TOO_LARGE = "sdk.tool-output-too-large"
# A subprocess Python's own API ran: it exited, a signal stopped it, it timed out, or it failed otherwise.
COMMAND_EXITED = "sdk.command-exited"
COMMAND_STOPPED = "sdk.command-stopped"
COMMAND_TIMED_OUT = "sdk.command-timed-out"
COMMAND_FAILED = "sdk.command-failed"

# Each message whose summary also says the error's class, by the message without it.
_WITH_TYPE = {EXTRACTOR_FAILED: EXTRACTOR_FAILED_WITH_TYPE, STAGE_FAILED: STAGE_FAILED_WITH_TYPE}


def _message(identifier, /, **args):
    """The message `identifier` with `args`, each text (a `str`) or a whole number (an `int`, such as an exit code or a byte
    count), never text a number is written in."""
    return {"id": identifier, "args": args}


def _with_type(said, kind):
    """`said`, which ends a summary, also saying the error's class `kind` when there is one; `None` when it can't."""
    if said is None or kind is None:
        return said
    typed = _WITH_TYPE.get(said["id"])
    return None if typed is None else _message(typed, **said["args"], type=kind)


def _stopped_args(name, number):
    """How the signal `number` stopped a process, as `sdk.tool-stopped` and `sdk.command-stopped` take it: by `name`, its
    name, when there is one, else by its number."""
    return {"by": "name", "signal": name} if name is not None else {"by": "number", "signal": number}


def _is_message(value):
    """Whether `value` is a message as `_message` makes one: an `id` and arguments of text or whole numbers."""
    if type(value) is not dict or type(value.get("id")) is not str or type(value.get("args")) is not dict:
        return False
    return all(type(name) is str and type(arg) in (str, int) for name, arg in value["args"].items())
