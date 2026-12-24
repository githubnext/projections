"""Running the helper: the inputs it reads, the environment it runs in and the facts it writes, or the extraction a
definition needs no Django for."""

from __future__ import annotations

import json
import os
import re
import sys
from dataclasses import dataclass
from typing import Any

from projections import ToolFailedError

from .._failure import Failure, failing, relay_warnings, reported
from .._values import InputError, json_text, text
from .constants import HELPER_DIRECTORY, HELPER_FILE, PURPOSE, SCHEMA
from .options import Options, check, check_root, helper_request

# The extraction a revision without the subject has: no items.
_EMPTY = {"protocolVersion": 0, "schema": SCHEMA, "entities": [], "relationships": []}


@dataclass
class Read:
    """What reading a definition gives: an `extraction` as it is (a pre-exported snapshot, or the empty one of a revision
    without the settings module), or the `facts` the helper wrote, which a composition draws the extraction from."""

    extraction: dict[str, Any] | None = None
    facts: Any = None


def read(request: Any, options: Options) -> Read:
    """Reads what the definition `request` runs names, as `options` say (checked as their inputs are before anything
    runs): its pre-exported snapshot, nothing for a revision without its settings module, or else the facts the helper
    writes after initializing Django with the project's own Python."""
    check(options)
    if options.snapshot is not None:
        try:
            return Read(extraction=pre_exported_snapshot(request, options.snapshot))
        except Exception as error:
            raise failing(
                "The pre-exported schema inputs.snapshot names can't be read: export it again as database/v0", error
            ) from error
    try:
        request.require_trust()
    except PermissionError as error:
        raise Failure(
            "Loading the Django models runs the project's code: review it and pass --trust, or set inputs.snapshot",
            str(error),
        ) from error
    names = _granted(request.definition)
    environment = request.tool_environment(names)
    environment["PYTHONDONTWRITEBYTECODE"] = "1"
    if options.settings is not None:
        environment["DJANGO_SETTINGS_MODULE"] = options.settings
    if not environment.get("DJANGO_SETTINGS_MODULE", "").strip():
        raise Failure(
            "No Django settings module is named: set inputs.settings, or name DJANGO_SETTINGS_MODULE in "
            "execution.environment",
            "Django requires inputs.settings or an explicitly supplied DJANGO_SETTINGS_MODULE environment variable",
        )
    # A revision without the settings module (before the project was added) has no schema. Without inputs.root its file
    # may be anywhere Python could import it from (a `src/` layout, beside `manage.py`), so only a revision with none
    # anywhere lacks it; with it, the module is under that directory.
    if not settings_exist(request, environment["DJANGO_SETTINGS_MODULE"].strip(), options.root):
        return Read(extraction=dict(_EMPTY))
    helper = os.path.join(os.path.dirname(os.path.abspath(__file__)), HELPER_DIRECTORY, HELPER_FILE)
    if not os.path.isfile(helper):
        raise Failure(
            "The Python helper that ships with Projections is missing: reinstall Projections",
            f"Django collection requires the installed Python helper assets ({helper})",
        )
    given = json.dumps(helper_request(request, options), ensure_ascii=False, separators=(",", ":"))
    try:
        output = request.run(
            options.python,
            [helper],
            purpose=PURPOSE,
            cwd=request.root,
            stdin=given,
            environment=environment,
            require_trust=False,
        )
    except ToolFailedError as error:
        said = reported(error.stdout)
        if said is None:
            raise
        summary, first, warnings = said
        sys.stderr.write(error.stderr)
        relay_warnings(warnings)
        raise Failure(f"{PURPOSE} failed: {summary}", first) from error
    sys.stderr.write(output.stderr)
    return Read(facts=json.loads(output.stdout))


def _granted(definition: dict) -> list[str]:
    """The names `execution.environment` grants, failing as the built-in does when it isn't a list of them."""
    granted = (definition.get("execution") or {}).get("environment")
    if granted is None:
        return []
    try:
        if not isinstance(granted, list):
            raise InputError("execution.environment must be an array")
        return [text(name, "execution.environment") for name in granted]
    except InputError as error:
        raise Failure(
            "execution.environment isn't a list of variable names: set it to the names of the variables Django needs",
            str(error),
        ) from error


def settings_exist(request: Any, module: str, root: str | None = None) -> bool:
    """Whether the revision has a file that could be the settings `module`: a `<module path>.py` or
    `<module path>/__init__.py` at any depth, or in `root` when the definition names the import root."""
    under = "**/"
    if root is not None:
        directory = check_root(root)
        under = f"{directory}/" if directory else ""
    path = module.replace(".", "/")
    return _subject_matches_any(request, [f"{under}{path}.py", f"{under}{path}/__init__.py"])


def _subject_matches_any(request: Any, patterns: list[str]) -> bool:
    """Whether one of `patterns` matches one of the project's files: those that do are the subject's anchors, or every
    one when none does, so a revision without any records them all as missing inputs."""
    files = request.files()
    matching = [pattern for pattern in patterns if any(_glob(pattern).match(file) for file in files)]
    for pattern in matching or patterns:
        request.subject_matches(pattern)
    return bool(matching)


def _glob(pattern: str) -> re.Pattern:
    """The SDKs' glob grammar: `*` within a folder, `**` across folders, `**/` any folders, `?` one character."""
    source, index = "^", 0
    while index < len(pattern):
        character = pattern[index]
        if pattern.startswith("**/", index):
            source, index = source + "(?:.*/)?", index + 3
            continue
        if pattern.startswith("**", index):
            source, index = source + ".*", index + 2
            continue
        source += {"*": "[^/]*", "?": "[^/]"}.get(character, re.escape(character))
        index += 1
    return re.compile(source + r"\Z")


def pre_exported_snapshot(request: Any, filename: str) -> dict[str, Any]:
    """The snapshot `filename` names, a pre-exported `database/v0` extraction, as every built-in reads one: a revision
    without it (before it was added) has an empty schema, and the snapshot is a missing input that makes the subject
    absent."""
    text(filename, "inputs.snapshot")
    if request.subject_exists(filename):
        value = database_extraction(json.loads(request.read_text(filename)))
    else:
        value = dict(_EMPTY)
    metadata = value.setdefault("metadata", {})
    if not isinstance(metadata, dict):
        raise ValueError("schema metadata must be an object")
    metadata["authority"] = "pre-exported database schema"
    metadata["snapshot"] = filename
    return value


def database_extraction(value: Any) -> dict[str, Any]:
    """`value` when it is a `database/v0` extraction whose columns each have a type."""
    if not (
        isinstance(value, dict)
        and value.get("protocolVersion") == 0
        and value.get("schema") == SCHEMA
        and isinstance(value.get("entities"), list)
        and isinstance(value.get("relationships"), list)
    ):
        raise ValueError(f"Exported extraction must have protocolVersion 0, schema {SCHEMA}, entities and relationships")
    for item in value["entities"] + value["relationships"]:
        if not isinstance(item, dict):
            raise ValueError("Exported item must be an object")
        if not isinstance(item.get("id"), str) or not isinstance(item.get("kind"), str):
            raise ValueError("Exported item requires id and kind")
    for entity in value["entities"]:
        if entity["kind"] == "column":
            text((entity.get("data") or {}).get("type"), f"Database column {json_text(entity['id'])} data.type")
    return value
