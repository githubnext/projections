"""The extractor's subject: the anchors it checks, and what an extraction reports of them."""

import re

from ._messages import _quoted, _say


# What the extractor found of its subject: `subject_exists()` and `subject_matches()` record each anchor they check,
# and `extraction()` reports it as `presence` and `missingInputs`, as the JavaScript helpers and the Rust SDK do.
_subject = {"checked": False, "found": False, "missing": set()}


def _anchor_name(anchor, glob=False):
    # Without a leading `./` or a trailing `/`; "" for the project itself, which only a path anchor may name.
    invalid = _say("anchor_invalid", anchor=_quoted(anchor))
    if not isinstance(anchor, str) or not anchor.strip():
        raise TypeError(invalid)
    if anchor.startswith("/") or ".." in anchor.split("/"):
        raise ValueError(_say("anchor_outside_project", anchor=_quoted(anchor)))
    name = anchor
    while name.startswith("./"):
        name = name[2:]
    name = name.rstrip("/")
    if name in ("", "."):
        if glob:
            raise TypeError(invalid)
        return ""
    return name


def _require_in_scope(name, project, scope, glob=False):
    # An anchor outside a declared scope is an error, not absence: the revision's files there aren't listed. A path, or
    # a pattern without a wildcard, must be in the scope; a pattern with one, only reach into it, since it can match
    # only below the folders before its first wildcard. A path's `*` and `?` are characters of its name.
    if not name or scope is None:
        return
    repository_path = f"{project}/{name}" if project else name
    segments = name.split("/")
    wildcard = next((index for index, segment in enumerate(segments) if glob and ("*" in segment or "?" in segment)), None)
    if wildcard is None:
        reachable = any(repository_path == entry or repository_path.startswith(entry + "/") for entry in scope)
    else:
        folder = "/".join(([project] if project else []) + segments[:wildcard])
        reachable = not folder or any(
            entry == folder or entry.startswith(folder + "/") or folder.startswith(entry + "/") for entry in scope
        )
    if not reachable:
        raise ValueError(_say("anchor_outside_scope", anchor=_quoted(repository_path), scope=", ".join(scope)))


def _anchor(name, exists):
    _subject["checked"] = True
    _subject["found"] = _subject["found"] or exists
    if not exists:
        _subject["missing"].add(name)


def _glob(pattern):
    # The Rust SDK's glob grammar: `*` within a segment, `**` across them, `**/` any folders, `?` one character.
    source, index = "^", 0
    while index < len(pattern):
        character = pattern[index]
        if character == "*" and pattern[index + 1 : index + 2] == "*":
            index += 1
            if pattern[index + 1 : index + 2] == "/":
                index += 1
                source += "(?:.*/)?"
            else:
                source += ".*"
        elif character == "*":
            source += "[^/]*"
        elif character == "?":
            source += "[^/]"
        else:
            source += re.escape(character)
        index += 1
    return re.compile(source + r"\Z")


def _by_bytes(name):
    return name.encode("utf-8", "surrogateescape")


def _with_subject(document):
    if _subject["missing"]:
        given = document.get("missingInputs")
        # A missingInputs that isn't a list of strings is left as given, for Projections to report.
        if given is None or (isinstance(given, list) and all(isinstance(item, str) for item in given)):
            document["missingInputs"] = sorted(set(given or []) | _subject["missing"], key=_by_bytes)
    if _subject["checked"] and "presence" not in document:
        if not _subject["found"] and (document["entities"] or document["relationships"]):
            missing = ", ".join(sorted(_subject["missing"], key=_by_bytes))
            raise ValueError(_say("subject_absent_with_items", missing=missing))
        document["presence"] = "present" if _subject["found"] else "absent"
    return document
