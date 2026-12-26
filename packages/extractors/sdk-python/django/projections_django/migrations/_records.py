"""What the replay builds: models, their fields, indexes and constraints, where each was declared, and what it can't
interpret."""

from __future__ import annotations

import copy
from dataclasses import dataclass, field
from typing import Optional

from ._swappable import Models, model_label, path
from .python import Call, Expr, render


@dataclass
class Origin:
    """Where something was declared: a migration file and line."""

    path: str
    line: int


@dataclass
class Field:
    """A field: the call that declares it (its class and arguments, every name resolved), and where."""

    call: Call
    origin: Origin

    def class_(self) -> str:
        """The class path the field's call names."""
        named = path(self.call.function)
        return named if named is not None else render(self.call.function)


@dataclass
class Item:
    """An index or constraint: its declaring call and where."""

    call: Call
    origin: Origin

    def name(self) -> Optional[str]:
        value = self.call.kwarg("name")
        return None if value is None else value.as_str()

    def fields(self) -> list[str]:
        """The field names its `fields` lists, descending ones with a leading `-`."""
        return strings(self.call.kwarg("fields"))


@dataclass
class Model:
    """A model as the migrations leave it: its app label, name, fields (in order) and options."""

    app: str
    name: str
    fields: list[tuple[str, Field]]
    origin: Origin
    db_table: Optional[str] = None
    comment: Optional[Expr] = None
    tablespace: Optional[str] = None
    managed: bool = True
    proxy: bool = False
    swappable: Optional[str] = None
    order_with_respect_to: Optional[str] = None
    unique_together: list[tuple[list[str], Origin]] = field(default_factory=list)
    index_together: list[tuple[list[str], Origin]] = field(default_factory=list)
    indexes: list[Item] = field(default_factory=list)
    constraints: list[Item] = field(default_factory=list)

    def field(self, name: str) -> Optional[Field]:
        return next((declared for named, declared in self.fields if named == name), None)

    def table(self) -> str:
        """The model's table: its `db_table`, or Django's `<app>_<model>`."""
        return self.db_table if self.db_table is not None else f"{self.app}_{self.name.lower()}"


@dataclass
class Opaque:
    """Content a static reading can't interpret: SQL, Python code, a custom operation or field class."""

    kind: str
    detail: str
    origin: Origin


def field_of(value: Optional[Expr], origin: Origin) -> Optional[Field]:
    """The field a value declares, when it is a field's call."""
    if isinstance(value, Call):
        return Field(copy.deepcopy(value), Origin(origin.path, value.line))
    return None


def strings(value: Optional[Expr]) -> list[str]:
    items = None if value is None else value.items()
    return [item.as_str() for item in items or [] if item.as_str() is not None]


def text(value: Optional[Expr]) -> Optional[str]:
    return None if value is None else value.as_str()


def together(value: Optional[Expr]) -> list[list[str]]:
    items = None if value is None else value.items()
    if items is None:
        return []
    # A single group may be written without its enclosing tuple.
    if all(item.as_str() is not None for item in items):
        return [strings(value)] if items else []
    return [strings(group) for group in items]


def calls(value: Optional[Expr]) -> list[Call]:
    items = None if value is None else value.items()
    return [copy.deepcopy(item) for item in items or [] if isinstance(item, Call)]


def reference(value: Expr, app: str, model: str, swappable: Models) -> Optional[tuple[str, str]]:
    """A model reference (`"shop.Product"`, `"Product"`, `"self"`) as `(app, lowercased model)`."""
    label = model_label(value, swappable)
    if label is None:
        return None
    if label == "self":
        return app, model.lower()
    if "." in label:
        named_app, named = label.split(".", 1)
        return named_app, named.lower()
    return app, label.lower()


