"""The built-in's inputs, read once from the definition (`options`) into the typed `Options` the stages are made with:
the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the stages make
too, so a value given by hand is checked as its input is."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Any, Optional

from projections import declared

from .._failure import Failure, failing
from .._values import InputError, text
from . import _fields
from ._fields import Backend
from .constants import DEFAULT_EXCLUDE, DEFAULT_USER_MODEL

__all__ = ["DEFAULT_USER_MODEL", "Globs", "Options", "Swappable", "options", "patterns"]

# What each invalid input is set to, in the built-in's words.
_INVALID_BACKEND = "inputs.backend isn't a backend this extractor knows: set it to postgresql, mysql or sqlite"
_INVALID_USER_MODEL = "inputs.userModel doesn't name a model: set it to app_label.ModelName, such as accounts.User"
_INVALID_SWAPPABLE = "inputs.swappable doesn't map settings to models: set each setting to app_label.ModelName"
_INVALID_FIELDS = (
    "inputs.fields doesn't map field classes to Django's: set each to a Django field class, such as DecimalField"
)


@dataclass
class Swappable:
    """The models swappable settings name: `AUTH_USER_MODEL`'s is `user_model` unless `settings` names another."""

    #: `inputs.userModel`, as `app_label.ModelName`.
    user_model: str = DEFAULT_USER_MODEL
    #: `inputs.swappable`: other settings' models, each as `app_label.ModelName`.
    settings: dict[str, str] = field(default_factory=dict)

    def model(self, setting: str) -> Optional[str]:
        """The model the swappable `setting` names."""
        if setting == "AUTH_USER_MODEL":
            return self.settings.get(setting, self.user_model)
        return self.settings.get(setting)


@dataclass
class Options:
    """The built-in's inputs: the files stage takes the apps and exclusions (`files`), the migrations, state and entities
    stages the swappable models (`migrations_stage`, `state_stage`, `entities`), and the entities stage the backend and
    the custom field classes too. The default reads every app outside test, fixture, example and vendored directories,
    with PostgreSQL's column types and Django's user model."""

    #: `inputs.apps` as written (a single glob as a list of one): globs of the app directories to read; `None` reads
    #: every app.
    apps: Optional[list[str]] = None
    #: `inputs.exclude` as written (a single glob as a list of one): globs of the app directories left out; `None` is
    #: `DEFAULT_EXCLUDE`.
    exclude: Optional[list[str]] = None
    #: `inputs.backend`: whose column types are shown.
    backend: Backend = Backend.POSTGRESQL
    #: `inputs.userModel` and `inputs.swappable`: the models swappable settings name.
    swappable: Swappable = field(default_factory=Swappable)
    #: `inputs.fields` as written: the Django field class each custom field class stands for.
    fields: dict[str, str] = field(default_factory=dict)


class Globs:
    """Globs over app directories, as the Rust SDK writes them (`*` within a directory, `**` across them, `?` one
    character); one ending in `/**` also matches the directory itself."""

    def __init__(self, written: list[str]) -> None:
        self._compiled = []
        for pattern in written:
            while pattern.startswith("./"):
                pattern = pattern[2:]
            pattern = pattern.rstrip("/")
            self._compiled.append(_Glob(pattern))
            if pattern.endswith("/**"):
                self._compiled.append(_Glob(pattern[: -len("/**")]))

    def matches(self, directory: str) -> bool:
        """Whether a glob matches the directory `directory`."""
        return any(glob.fullmatch(directory) for glob in self._compiled)


class _Glob:
    """A glob, matched in time proportional to its length times the text's, never by backtracking: `*` is any run of
    characters but `/`, `**/` any run of whole directories, `**` any run of characters, `?` one character but `/`."""

    # Each part's kind: a literal character, `?`, `*`, `**` and `**/`.
    _LITERAL, _ONE, _STAR, _ANY, _DIRECTORIES = range(5)

    def __init__(self, pattern: str) -> None:
        self._parts: list[tuple[int, str]] = []
        index = 0
        while index < len(pattern):
            c = pattern[index]
            if c == "*" and pattern[index + 1 : index + 2] == "*":
                index += 1
                if pattern[index + 1 : index + 2] == "/":
                    index += 1
                    self._parts.append((self._DIRECTORIES, ""))
                else:
                    self._parts.append((self._ANY, ""))
            elif c == "*":
                self._parts.append((self._STAR, ""))
            elif c == "?":
                self._parts.append((self._ONE, ""))
            else:
                self._parts.append((self._LITERAL, c))
            index += 1

    def fullmatch(self, text: str) -> bool:
        """Whether the glob matches all of `text`."""
        size = len(text)
        # `rest[j]`: whether the parts from the current one on match `text[j:]`; the last row is the end of the glob.
        rest = [j == size for j in range(size + 1)]
        for kind, literal in reversed(self._parts):
            here = [False] * (size + 1)
            # `within[j]`: whether a `**/` matches from `j`, past a `/` at or after it.
            within = False
            for j in range(size, -1, -1):
                c = text[j] if j < size else None
                if kind == self._LITERAL:
                    here[j] = c == literal and rest[j + 1]
                elif kind == self._ONE:
                    here[j] = c is not None and c != "/" and rest[j + 1]
                elif kind == self._STAR:
                    here[j] = rest[j] or (c is not None and c != "/" and here[j + 1])
                elif kind == self._ANY:
                    here[j] = rest[j] or (c is not None and here[j + 1])
                else:
                    within = c is not None and ((c == "/" and rest[j + 1]) or within)
                    here[j] = rest[j] or within
            rest = here
        return rest[0]


def patterns(value: Any, label: str) -> list[str]:
    """The globs an input names: a glob, or a list of them."""
    if isinstance(value, str):
        return [text(value, label)]
    if not isinstance(value, list):
        raise InputError(f"{label} must be an array")
    return [text(item, label) for item in value]


def options(definition: dict) -> Options:
    """The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.backend`,
    `inputs.userModel`, `inputs.swappable`, `inputs.fields`, `inputs.apps`, then `inputs.exclude`."""
    inputs = definition.get("inputs")
    inputs = inputs if isinstance(inputs, dict) else {}
    backend = Backend.POSTGRESQL
    if "backend" in inputs:
        try:
            backend = Backend.parse(text(inputs["backend"], "inputs.backend"))
        except ValueError as error:
            raise failing(_INVALID_BACKEND, error) from error
    user_model = DEFAULT_USER_MODEL
    if "userModel" in inputs:
        try:
            user_model = text(inputs["userModel"], "inputs.userModel")
            _check_model(user_model, "inputs.userModel")
        except InputError as error:
            raise failing(_INVALID_USER_MODEL, error) from error
    settings = {}
    if "swappable" in inputs:
        try:
            for setting, model in _object(inputs["swappable"], "inputs.swappable"):
                label = f"inputs.swappable.{setting}"
                settings[setting] = text(model, label)
                _check_model(settings[setting], label)
        except InputError as error:
            raise failing(_INVALID_SWAPPABLE, error) from error
    written = {}
    if "fields" in inputs:
        try:
            for class_, django in _object(inputs["fields"], "inputs.fields"):
                written[class_] = text(django, f"inputs.fields.{class_}")
                _field_of(class_, written[class_])
        except InputError as error:
            raise failing(_INVALID_FIELDS, error) from error
    apps = _listed(inputs, "apps")
    exclude = _listed(inputs, "exclude")
    return Options(apps, exclude, backend, Swappable(user_model, settings), written)


def _object(value: Any, label: str) -> list[tuple[str, Any]]:
    """An object's members, in byte order of their names, as the Rust built-in read them."""
    if not isinstance(value, dict):
        raise InputError(f"{label} must be an object")
    return sorted(value.items())


def _listed(inputs: dict, name: str) -> Optional[list[str]]:
    label = f"inputs.{name}"
    if name not in inputs:
        return None
    try:
        written = patterns(inputs[name], label)
    except InputError as error:
        raise _invalid_globs(label, error) from error
    globs(written, label)
    return written


def _check_model(model: str, label: str) -> None:
    """That `model` is what the input `label` must name: a nonempty string without NULs, `app_label.ModelName`."""
    text(model, label)
    app, dot, name = model.partition(".")
    if not dot or not app or not name or "." in name:
        raise InputError(f"{label} must name a model as app_label.ModelName, not {model}")


def check_swappable(swappable: Swappable) -> None:
    """That `swappable`'s models are what `inputs.userModel`'s and `inputs.swappable`'s must be."""
    try:
        _check_model(swappable.user_model, "inputs.userModel")
    except InputError as error:
        raise failing(_INVALID_USER_MODEL, error) from error
    for setting, model in sorted(swappable.settings.items()):
        try:
            _check_model(model, f"inputs.swappable.{setting}")
        except InputError as error:
            raise failing(_INVALID_SWAPPABLE, error) from error


def fields_of(fields: dict[str, str]) -> dict[str, str]:
    """The Django field class each custom field class in `fields` stands for, as `inputs.fields` names them: each a
    nonempty string without NULs that is a Django field class."""
    known = {}
    for class_, django in sorted(fields.items()):
        try:
            known[class_] = _field_of(class_, django)
        except InputError as error:
            raise failing(_INVALID_FIELDS, error) from error
    return known


def _field_of(class_: str, django: str) -> str:
    """The Django field class the custom field class `class_` stands for, `django` as `inputs.fields` names it."""
    label = f"inputs.fields.{class_}"
    text(django, label)
    found = _fields.known(django)
    if found is None:
        raise InputError(f"{label} must be a Django field class, such as ForeignKey, not {django}")
    return found


def globs(written: list[str], label: str) -> Globs:
    """The globs `written` names, as the input `label`'s are read: each a nonempty string without NULs, whose folders
    are separated with `/` alone, as every declared path's are (`projections.declared`)."""
    try:
        for pattern in written:
            text(pattern, label)
            declared(pattern)
    except (InputError, ValueError) as error:
        raise _invalid_globs(label, error) from error
    return Globs(written)


def exclusions(exclude: Optional[list[str]]) -> Globs:
    """The app directories `exclude` leaves out (`Options.exclude`), `DEFAULT_EXCLUDE` without it."""
    return Globs(list(DEFAULT_EXCLUDE)) if exclude is None else globs(exclude, "inputs.exclude")


def _invalid_globs(label: str, error: Exception) -> Failure:
    return failing(f"{label} isn't a list of app directory globs: set it to a glob, or an array of them", error)
