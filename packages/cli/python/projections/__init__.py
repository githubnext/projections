"""Write a Projections extractor in Python without handling its protocol.

    from projections import request, result

    entities = {}
    for name in sorted(os.listdir(request.root)):
        entities[f"directory:{name}"] = {"kind": "directory", "label": name}
    result(entities=entities)

`request` is the extractor request, read from stdin the first time it is used,
with accessors for what extractors usually read. `result()` writes the
extraction to stdout: entities and relationships, as lists or as dicts keyed by
ID, in order of ID, with the protocol's fields filled in. `warn()` reports
something about the revision without failing, and `fail()` ends the extractor
with why it failed, so Projections names that rather than a line of stderr.

Projections puts this module on PYTHONPATH when it runs a custom extractor, so
there is nothing to install; `projections __python-path` prints its directory,
to run an extractor by hand. Underneath, an extractor reads one JSON request on
stdin and writes one JSON extraction on stdout, which any language can do
without it (docs/contracts/extractors.md). Python 3.9 or later; standard library
only.
"""

import json
import os
import re
import subprocess
import sys
from collections.abc import Iterable, Mapping

from ._messages import _article, _described, _quoted
from ._report import MAX_WARNINGS, _warnings, fail, warn
from ._tokens import TOKEN_ESTIMATORS, estimate_tokens

__all__ = [
    "DEFAULT_SCHEMA",
    "MAX_WARNINGS",
    "PROTOCOL_VERSION",
    "TOKEN_ESTIMATORS",
    "Request",
    "estimate_tokens",
    "extraction",
    "fail",
    "read_request",
    "request",
    "result",
    "warn",
]

#: The extractor protocol's version, of requests and extractions.
PROTOCOL_VERSION = 0
#: The domain schema `result()` writes unless told otherwise: the general one.
DEFAULT_SCHEMA = "graph/v0"

# An extraction's optional fields, besides its entities and relationships.
_OPTIONAL = ("metadata", "missingInputs", "presence", "vocabularies", "volatile")
_PYTHONIC = {"missing_inputs": "missingInputs"}
_REQUIRED = {
    "entities": (("kind", "label"), "entity"),
    "relationships": (("kind", "from", "to"), "relationship"),
}


class Request(dict):
    """The extractor request: the protocol's JSON object, as a dict, with accessors.

    `request["repository"]["root"]` and the rest of the protocol still work.
    """

    @property
    def repository(self):
        """`repository`: where the examined revision is and what it is."""
        return self.get("repository") or {}

    @property
    def project(self):
        """The definition's project, relative to the repository's root and `/`-separated; `""` for the root."""
        return self.repository.get("project") or ""

    @property
    def repository_root(self):
        """The examined revision's root directory (`repository.root`)."""
        root = self.repository.get("root")
        if not isinstance(root, str) or not root:
            raise RuntimeError("This request has no repository.root, so the extractor can't read the examined revision")
        return root

    @property
    def root(self):
        """The project's directory in the examined revision: read its files here, and give evidence relative to it."""
        return _within(self.repository_root, self.project)

    def files(self):
        """The project's files in the examined revision, project-relative, `/`-separated and in byte order.

        Only those in `repository.scope` when it declares one. They are the revision's own files, what Git lists for it
        (a commit's tree; in the working tree, tracked files and untracked ones it doesn't ignore), and the build output
        the definition declares (`repository.buildOutputs`), even where Git ignores it. The runner lists them before
        any prepare step runs (`repository.files`), so they are the same in every workspace mode, and installed
        dependencies and generated files are never among them, though they stay on disk to read by path. List the
        revision's files with this rather than walking `root` or running `git ls-files` yourself, which fails in a copy.
        """
        # Listed from the repository's root, so a revision from before a nested project existed has no files in it.
        root = self.repository_root
        listing = (self.repository.get("files") or {}).get("file")
        if listing:
            names = _listed_before(listing)
        elif self.repository.get("mode") == "materialized":
            names = _walk(root)
        else:
            names = _listed(root)
        names = [*names, *(self.repository.get("buildOutputs") or [])]
        scope = self.repository.get("scope")
        prefix = f"{self.project}/" if self.project else ""

        def in_scope(path):
            return scope is None or any(path == entry or path.startswith(entry + "/") for entry in scope)

        files = {path[len(prefix) :] for path in names if path.startswith(prefix) and in_scope(path)}
        return sorted(files, key=lambda name: name.encode("utf-8", "surrogateescape"))

    def subject_exists(self, path):
        """Whether `path`, an anchor of what the projection describes (its subject: a workflow, a manifest, a schema
        file), is one of the project's `files()` or a folder holding some.

        One that isn't is recorded as a missing input, and `result()` reports the subject's `presence`: `absent` when no
        anchor checked exists (the extraction must then have no items), else `present`. Don't check inputs whose
        absence leaves the subject in place this way.
        """
        name = _anchor_name(path)
        # As the Rust SDK does, an anchor outside a declared scope is an error, not absence: the revision's files there aren't listed.
        scope = self.repository.get("scope")
        repository_path = f"{self.project}/{name}" if self.project else name
        if name and scope is not None and not any(repository_path == entry or repository_path.startswith(entry + "/") for entry in scope):
            raise ValueError(
                f"The anchor {_quoted(repository_path)} is outside the declared scope ({', '.join(scope)}); "
                "declare it in the definition's scope"
            )
        files = self._listing()
        exists = not name or any(file == name or file.startswith(name + "/") for file in files)
        _anchor(name, exists)
        return exists

    def subject_matches(self, pattern):
        """`subject_exists()` for a glob anchor: whether `pattern` (`*` within a folder, `**` across folders, `?` one
        character) matches one of the project's `files()`. One that matches none is recorded as a missing input."""
        name = _anchor_name(pattern, glob=True)
        expression = _glob(name)
        matches = any(expression.match(file) for file in self._listing())
        _anchor(name, matches)
        return matches

    def _listing(self):
        if not hasattr(self, "_files"):
            self._files = self.files()
        return self._files

    @property
    def checkout(self):
        """The project's directory where its dependencies (a virtualenv, node_modules) are installed, or None."""
        checkout = self.repository.get("checkout")
        return _within(checkout, self.project) if isinstance(checkout, str) and checkout else None

    @property
    def cache_directory(self):
        """The custom extractor's own cache directory for its projection (also PROJECTIONS_EXTRACTOR_CACHE), or None:
        kept across runs and revisions for what it builds and downloads, never its extractions."""
        directory = (self.get("cache") or {}).get("directory")
        return directory if isinstance(directory, str) and directory else None

    @property
    def id(self):
        """The projection's ID."""
        return (self.get("projection") or {}).get("id")

    @property
    def definition(self):
        """The projection's definition."""
        return (self.get("projection") or {}).get("definition") or {}

    @property
    def inputs(self):
        """The definition's `inputs`, or `{}`."""
        return self.definition.get("inputs") or {}

    @property
    def upstream(self):
        """The upstream built-in extractions the definition names, by name, or `{}`."""
        return self.get("upstream") or {}

    @property
    def trusted(self):
        """Whether the run is trusted (`--trust`)."""
        return (self.get("capabilities") or {}).get("trusted") is True

    def estimate_tokens(self, text, family=None):
        """Estimates how many tokens a language model counts in `text`, with the estimator version and family the
        definition's `tokens` names (`family` overrides its family). A definition without `tokens` is an error: the
        version is never implicit, so an extraction's estimates are the same in every release."""
        settings = self.definition.get("tokens")
        if not settings:
            raise ValueError('estimate_tokens needs the definition to name a token estimator: add "tokens": {"estimator": "1"} to it')
        return estimate_tokens(text, estimator=settings["estimator"], family=family or settings.get("family"))


def _listed_before(file):
    """The revision's own files the runner listed in `file` (`repository.files.file`): a JSON array of paths."""
    with open(file, encoding="utf-8") as listing:
        names = json.load(listing)
    if not isinstance(names, list) or not all(isinstance(name, str) for name in names):
        raise RuntimeError(f"The revision's file list {file} is not an array of paths")
    return names


def _walk(directory, prefix=""):
    """Files and symlinks under `directory`, `/`-separated and relative to it, without following symlinked directories."""
    names = []
    with os.scandir(directory) as entries:
        for entry in entries:
            name = prefix + entry.name
            if entry.is_dir(follow_symlinks=False):
                names.extend(_walk(entry.path, name + "/"))
            elif entry.is_file(follow_symlinks=False) or entry.is_symlink():
                names.append(name)
    return names


def _listed(directory):
    """What Git lists in the checkout directory `directory`, relative to it: tracked files and untracked ones it doesn't ignore."""
    output = subprocess.run(
        ["git", "-c", "core.fsmonitor=false", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=directory,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        check=True,
    ).stdout.decode("utf-8", "surrogateescape")
    # A tracked file deleted from the working tree is listed too, and a nested repository as `name/`.
    return [
        name
        for name in output.split("\0")
        if name and not name.endswith("/") and os.path.lexists(os.path.join(directory, name))
        and (os.path.islink(os.path.join(directory, name)) or os.path.isfile(os.path.join(directory, name)))
    ]


# What the extractor found of its subject: `subject_exists()` and `subject_matches()` record each anchor they check,
# and `extraction()` reports it as `presence` and `missingInputs`, as the JavaScript helpers and the Rust SDK do.
_subject = {"checked": False, "found": False, "missing": set()}


def _anchor_name(anchor, glob=False):
    # Without a leading `./` or a trailing `/`; "" for the project itself, which only a path anchor may name.
    invalid = f"An anchor of the subject is a nonempty project-relative path or glob, not {_quoted(anchor)}"
    if not isinstance(anchor, str) or not anchor.strip():
        raise TypeError(invalid)
    if anchor.startswith("/") or ".." in anchor.split("/"):
        raise ValueError(f"The anchor {_quoted(anchor)} isn't within the project; name it relative to the project")
    name = anchor
    while name.startswith("./"):
        name = name[2:]
    name = name.rstrip("/")
    if name in ("", "."):
        if glob:
            raise TypeError(invalid)
        return ""
    return name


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
            raise ValueError(
                f"None of the extractor's subject exists at the revision ({missing}), "
                "but its extraction has items; return none when its subject is absent"
            )
        document["presence"] = "present" if _subject["found"] else "absent"
    return document


def _within(directory, project):
    return os.path.join(directory, *project.split("/")) if project else directory


def read_request(stream=None):
    """Reads the extractor request from `stream` (default: stdin) and returns it as a `Request`."""
    stream = sys.stdin if stream is None else stream
    if stream.isatty():
        raise RuntimeError(
            "No extractor request on stdin. Projections sends one when it runs this extractor "
            "(projections show -p <id> --trust); to run it by hand, pipe a request in"
        )
    data = stream.buffer.read() if hasattr(stream, "buffer") else stream.read()
    if isinstance(data, bytes):
        data = data.decode("utf-8")
    try:
        value = json.loads(data)
    except ValueError as error:
        raise ValueError(f"The extractor request on stdin is not JSON: {error}") from None
    if not isinstance(value, dict):
        raise ValueError("The extractor request on stdin is not a JSON object")
    version = value.get("protocolVersion")
    if isinstance(version, bool) or version != PROTOCOL_VERSION:
        has = f"protocolVersion {_quoted(version)}" if "protocolVersion" in value else "no protocolVersion"
        raise ValueError(
            f"The extractor request has {has}; this module speaks {PROTOCOL_VERSION}. "
            "Use the module of the Projections that runs the extractor"
        )
    return Request(value)


_request = None


def __getattr__(name):
    # `from projections import request` reads stdin then, not when the module is imported.
    global _request
    if name == "request":
        if _request is None:
            _request = read_request()
        return _request
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def _sort_key(identifier):
    # The Engine's order: UTF-16 code units, which big-endian UTF-16 bytes compare in.
    return identifier.encode("utf-16-be", "surrogatepass")


def _items(items, field):
    required, singular = _REQUIRED[field]
    listed = []
    if isinstance(items, Mapping):
        for key, item in items.items():
            if not isinstance(item, Mapping):
                raise TypeError(f"{field}[{_quoted(key)}] is {_described(item)}, not an object")
            if "id" in item and item["id"] != key:
                raise ValueError(f"{field}[{_quoted(key)}] has the id {_quoted(item['id'])}; give it its key's, or none")
            listed.append({"id": key, **item})
    elif isinstance(items, (str, bytes)) or not isinstance(items, Iterable):
        raise TypeError(f"{field} must be an array of objects, or an object of them keyed by ID, not {_described(items)}")
    else:
        for index, item in enumerate(items):
            if not isinstance(item, Mapping):
                raise TypeError(f"{field}[{index}] is {_described(item)}, not an object")
            if "id" not in item:
                raise ValueError(f"{field}[{index}] has no id")
            listed.append(dict(item))
    for item in listed:
        identifier = item["id"]
        if not isinstance(identifier, str) or not identifier:
            raise ValueError(f"{_article(singular).capitalize()}'s id must be a nonempty string, not {_quoted(identifier)}")
        for name in required:
            if not isinstance(item.get(name), str):
                raise ValueError(f"The {singular} {_quoted(identifier)} needs {name}, a string")
    return sorted(listed, key=lambda item: _sort_key(item["id"]))


def extraction(entities=(), relationships=(), *, schema=None, **fields):
    """The extraction `result()` writes, without writing it.

    `entities` and `relationships` are lists of dicts with an `id`, or dicts of
    them keyed by ID. Every entity needs `kind` and `label`; every relationship
    `kind`, `from` and `to`. `schema` is the domain schema (default `graph/v0`).
    `fields` adds the extraction's optional `metadata`, `volatile`,
    `vocabularies`, `presence` and `missingInputs` (or `missing_inputs`).
    When the extractor checked its subject (`request.subject_exists()`,
    `request.subject_matches()`), the anchors it lacks are added to
    `missingInputs`, and `presence` is filled in unless given: `absent` when
    none exists, which fails if there are items, else `present`.
    """
    schema = DEFAULT_SCHEMA if schema is None else schema
    if not isinstance(schema, str) or "/" not in schema:
        raise ValueError(f"schema must name a domain schema, such as {_quoted(DEFAULT_SCHEMA)}, not {_quoted(schema)}")
    document = {
        "protocolVersion": PROTOCOL_VERSION,
        "schema": schema,
        "entities": _items(entities, "entities"),
        "relationships": _items(relationships, "relationships"),
    }
    seen = set()
    for item in document["entities"] + document["relationships"]:
        if item["id"] in seen:
            raise ValueError(f"Two items have the id {_quoted(item['id'])}; entities and relationships share one set of IDs")
        seen.add(item["id"])
    for name, value in fields.items():
        name = _PYTHONIC.get(name, name)
        if name not in _OPTIONAL:
            raise TypeError(
                f"An extraction has no field {_quoted(name)}; besides its entities and relationships it may have "
                + ", ".join(_OPTIONAL)
            )
        if value is not None:
            document[name] = value
    return _with_subject(document)


_written = False


def result(entities=(), relationships=(), *, schema=None, **fields):
    """Writes the extraction to stdout, with the warnings `warn()` reported beside it, and returns it. Call it once, with
    everything; see `extraction()`."""
    global _written
    if _written:
        raise RuntimeError("result() already wrote this extractor's extraction; call it once, with everything")
    document = extraction(entities, relationships, schema=schema, **fields)
    # The warnings travel beside the extraction; Projections takes them off before reading it.
    text = _json(dict(document, warnings=_warnings) if _warnings else document)
    sys.stdout.flush()
    buffer = getattr(sys.stdout, "buffer", None)
    if buffer is not None:
        buffer.write(text.encode("utf-8"))
        buffer.flush()
    else:
        sys.stdout.write(text)
        sys.stdout.flush()
    _written = True
    return document


def _json(document):
    def encode(value):
        return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"))

    advice = "use dicts, lists, strings, finite numbers, booleans and None"
    try:
        return encode(document)
    except (TypeError, ValueError) as error:
        # Name the item whose value JSON can't hold.
        for item in document["entities"] + document["relationships"]:
            try:
                encode(item)
            except (TypeError, ValueError):
                raise ValueError(f"The item {_quoted(item['id'])} holds a value JSON can't represent ({error}); {advice}") from None
        raise ValueError(f"The extraction holds a value JSON can't represent ({error}); {advice}") from None
