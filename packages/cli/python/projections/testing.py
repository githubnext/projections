"""Test helpers for extractors: a request for a fixture directory (`fixture_request`), a run with its own record of the
subject (`isolated`), golden files (`match_golden`), and the check for a pipeline composed on top of a built-in's
(`compose`). Test time, as `@githubnext/projections-sdk/extractor/testing` is for TypeScript."""

from __future__ import annotations

import copy
import json
import os
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from typing import Any, TypeVar

from . import _subject
from ._canonical import canonical_json
from ._contract import PROTOCOL_VERSION
from ._extraction import _sort_key
from ._messages import _quoted, _say

__all__ = ["UPDATE_GOLDEN", "Composition", "compose", "fixture_request", "isolated", "match_golden"]

T = TypeVar("T")

#: The environment variable that makes `match_golden` write golden files rather than compare with them.
UPDATE_GOLDEN = "PROJECTIONS_UPDATE_GOLDEN"
# The deepest an extraction's JSON nests, counted from the document as depth zero, as the TypeScript harness allows.
_MAX_EXTRACTION_DEPTH = 50
_ENTITY_NEEDS = ("kind", "label")
_RELATIONSHIP_NEEDS = ("kind", "from", "to")


def fixture_request(root: str, *, inputs: Mapping[str, Any] | None = None, trusted: bool = False, id: str = "fixture") -> Any:  # noqa: A002 - the projection's `id`, as the protocol names it
    """A request for the revision in `root`, a fixture directory: what the runner would send an extractor for a copy of
    that revision, its files those under `root` (walked, so a fixture needs no Git repository). Pass it to the function
    your extractor's process runs, instead of reading stdin."""
    from . import Request

    absolute = os.path.abspath(root)
    definition = {"id": id, "extractor": {"command": ["python3"]}, "renderer": "graph", "inputs": dict(inputs or {})}
    return Request(
        {
            "protocolVersion": PROTOCOL_VERSION,
            "projection": {"id": id, "definition": definition},
            "repository": {"root": absolute, "checkout": absolute, "mode": "materialized"},
            "capabilities": {"trusted": trusted, "network": False},
        }
    )


def isolated(extract: Callable[[], T]) -> T:
    """Runs `extract` with its own record of which anchors of the subject (`request.subject_exists()`,
    `request.subject_matches()`) it found, as a fresh extractor process has: without it, a second extraction in one test
    process would count the first one's."""
    saved = copy.deepcopy(_subject._subject)
    _subject._subject.update(checked=False, found=False, missing=set())
    try:
        return extract()
    finally:
        _subject._subject.clear()
        _subject._subject.update(saved)


def match_golden(file: str, value: Any) -> None:
    """Checks `value` against the golden file `file` (JSON, two-space indented, ending in a newline), and fails, naming
    the file, when they differ or the file is missing. With `PROJECTIONS_UPDATE_GOLDEN=1` in the environment, it writes
    the file instead: review each difference before committing it."""
    text = json.dumps(value, indent=2, ensure_ascii=False) + "\n"
    if os.environ.get(UPDATE_GOLDEN) == "1":
        os.makedirs(os.path.dirname(os.path.abspath(file)), exist_ok=True)
        with open(file, "w", encoding="utf-8", newline="\n") as golden:
            golden.write(text)
        return
    try:
        with open(file, encoding="utf-8", newline="") as golden:
            expected = golden.read()
    except FileNotFoundError:
        raise AssertionError(f"No golden file {file}: run with {UPDATE_GOLDEN}=1 to write it, then review it") from None
    if expected != text:
        raise AssertionError(f"{file} differs from the value: if the change is intended, run with {UPDATE_GOLDEN}=1 and review the difference")


@dataclass(frozen=True)
class Composition:
    """What `compose` returns for the extension's own assertions: both extractions, checked and in ID order, and the IDs
    of the items the extension adds."""

    built_in: dict[str, Any]
    extraction: dict[str, Any]
    added: list[str]


def _depth(value: Any, depth: int = 0) -> None:
    if depth > _MAX_EXTRACTION_DEPTH:
        raise ValueError(f"Extraction JSON nesting exceeds {_MAX_EXTRACTION_DEPTH} levels")
    children = value.values() if isinstance(value, Mapping) else value if isinstance(value, list) else ()
    for child in children:
        _depth(child, depth + 1)


def _malformed(where: str) -> ValueError:
    return ValueError(f"Extraction is not well formed: {where}")


def _items(document: Mapping[str, Any], field: str, needs: tuple[str, ...]) -> list[dict[str, Any]]:
    items = document.get(field)
    if not isinstance(items, list):
        raise _malformed(f"/{field} must be an array")
    for index, item in enumerate(items):
        if not isinstance(item, Mapping):
            raise _malformed(f"/{field}/{index} must be an object")
        for name in ("id", *needs):
            if not isinstance(item.get(name), str) or (name != "label" and not item[name]):
                raise _malformed(f"/{field}/{index}/{name} must be a nonempty string")
        previous = item.get("previousIds")
        if previous is not None and not (isinstance(previous, list) and all(isinstance(each, str) for each in previous)):
            raise _malformed(f"/{field}/{index}/previousIds must be an array of strings")
    return sorted((dict(item) for item in items), key=lambda item: _sort_key(item["id"]))


def _normalized(document: Any) -> dict[str, Any]:
    """`document` checked as an extraction and copied, its items in ID order."""
    if not isinstance(document, Mapping):
        raise _malformed("an extraction is an object")
    canonical_json(document)
    _depth(document)
    if document.get("protocolVersion") != PROTOCOL_VERSION or isinstance(document.get("protocolVersion"), bool):
        raise _malformed(f"/protocolVersion must be {PROTOCOL_VERSION}")
    if not isinstance(document.get("schema"), str) or "/" not in document["schema"]:
        raise _malformed("/schema must name a domain schema")
    normalized = copy.deepcopy(dict(document))
    normalized["entities"] = _items(document, "entities", _ENTITY_NEEDS)
    normalized["relationships"] = _items(document, "relationships", _RELATIONSHIP_NEEDS)
    ids: set[str] = set()
    for item in normalized["entities"] + normalized["relationships"]:
        if item["id"] in ids:
            raise _malformed(f"two items have the id {_quoted(item['id'])}")
        ids.add(item["id"])
    claims: dict[str, str] = {}
    for field in ("entities", "relationships"):
        for item in normalized[field]:
            for previous in item.get("previousIds") or []:
                claimed = claims.get(previous)
                if previous in ids or (claimed is not None and claimed != field):
                    raise ValueError(_say("extension_ambiguous_previous_id", id=_quoted(previous)))
                claims[previous] = field
    drawn = {entity["id"] for entity in normalized["entities"]}
    for edge in normalized["relationships"]:
        if edge["from"] not in drawn or edge["to"] not in drawn:
            raise ValueError(f"Relationship {edge['id']} has an endpoint not drawn by the extraction")
    return normalized


def compose(
    built_in: Callable[[], Mapping[str, Any]],
    extend: Callable[[], Mapping[str, Any]],
    *,
    equivalent: Callable[[Mapping[str, Any], Mapping[str, Any]], bool] | None = None,
) -> Composition:
    """Checks that an extension, a pipeline composed on top of a built-in's, preserves every item the built-in draws,
    unchanged, keeps its schema and draws the same extraction when run again; returns both extractions and the items it
    adds, for the extension's own assertions. `built_in` and `extend` each run a fresh analysis and pipeline, each with
    its own record of the subject (`isolated`). `equivalent` is a documented built-in-specific exception to exact
    preservation, if any: whether an item the extension changed still counts as the built-in's."""
    # Checked and copied before the extension runs, which could change what the built-in's run shares with it.
    before = _normalized(isolated(built_in))
    drawn = isolated(extend)
    if not isinstance(drawn, Mapping) or before["schema"] != drawn.get("schema"):
        raise ValueError(_say("extension_changed_schema"))
    extended = _normalized(drawn)
    repeated = _normalized(isolated(extend))
    if canonical_json(extended) != canonical_json(repeated):
        raise ValueError(_say("extension_not_deterministic"))

    def same(old: Mapping[str, Any], new: Mapping[str, Any]) -> bool:
        if canonical_json(old) == canonical_json(new):
            return True
        return equivalent is not None and equivalent(copy.deepcopy(old), copy.deepcopy(new)) is True

    for field in ("entities", "relationships"):
        by_id = {item["id"]: item for item in extended[field]}
        for item in before[field]:
            found = by_id.get(item["id"])
            if found is None:
                raise ValueError(_say("extension_lost_item", id=item["id"]))
            if not same(item, found):
                raise ValueError(_say("extension_changed_item", id=item["id"]))
    existing = {item["id"] for item in before["entities"] + before["relationships"]}
    added = sorted((item["id"] for item in extended["entities"] + extended["relationships"] if item["id"] not in existing), key=_sort_key)
    return Composition(built_in=before, extraction=extended, added=added)
