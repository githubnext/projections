"""The `database/v0` extraction of the project state: tables, columns, keys, indexes and constraints, with the identities
`django-schema` gives them."""

from __future__ import annotations

import copy
from dataclasses import dataclass
from typing import Any, Optional

from .._failure import Failure
from .._values import json_text
from . import _fields
from ._drawing import (
    AUTOMATIC_KEYS,
    CASCADE,
    CONTRIB,
    Settings,
    column_name,
    column_data,
    definition,
    evidence,
    flag,
    implicit_key,
    Target,
    column_id,
    item_id,
    table_id,
    value,
)
from ._swappable import path, swappable_setting
from .constants import KEY_DEPTH
from .python import Bool, Call, Name, Number, Str, render
from .state import Field, Model, Opaque, Origin, State, reference

__all__ = ["Built", "Settings", "build", "column_id", "table_id", "value"]


@dataclass
class Built:
    """What building an extraction found: its entities and relationships, in the order they were drawn, the custom field
    classes and relations to swappable settings no input names (`opaque`), and the models outside the apps read that
    keys reference (`external`)."""

    entities: list[dict[str, Any]]
    relationships: list[dict[str, Any]]
    opaque: list[Opaque]
    external: list[str]


class _Builder:
    def __init__(self, settings: Settings, models: dict[tuple[str, str], Model]) -> None:
        self.settings = settings
        #: The models with tables, by app and lowercased name.
        self.models = models
        self.entities: list[dict[str, Any]] = []
        self.relationships: list[dict[str, Any]] = []
        self.ids: set[str] = set()
        self.opaque: list[Opaque] = []
        self.external: set[str] = set()
        #: The columns of each table built, by table name.
        self.columns: dict[str, set[str]] = {}

    def entity(self, kind: str, identity: str, label: str, data: dict[str, Any], origin: Origin) -> bool:
        if identity in self.ids:
            if kind == "constraint":
                # The same key declared twice (a unique field and a one-column unique_together) is one key.
                return False
            raise Failure(
                "The migrations declare one table, column or key twice: give each model its own table",
                {
                    "message": f"{identity} is declared more than once; two models may share a table",
                    "path": origin.path,
                    "line": origin.line,
                },
            )
        self.ids.add(identity)
        self.entities.append(
            {
                "id": identity,
                "kind": kind,
                "label": label,
                "data": data,
                "confidence": "authoritative",
                "evidence": evidence(origin),
            }
        )
        return True

    def relationship(self, kind: str, start: str, end: str, discriminator: str, origin: Origin) -> None:
        identity = item_id(kind, [start, end, discriminator])
        if identity not in self.ids:
            self.ids.add(identity)
            self.relationships.append(
                {
                    "id": identity,
                    "kind": kind,
                    "from": start,
                    "to": end,
                    "confidence": "authoritative",
                    "evidence": evidence(origin),
                }
            )

    def quiet_class(self, declared: Field) -> Optional[str]:
        """The Django class a field is (its own, or the one `inputs.fields` maps a custom class to), or `None` for a
        custom class."""
        named = declared.class_()
        found = _fields.django_class(named)
        return found if found is not None else self.settings.fields.get(named)

    def class_(self, model: Model, name: str, declared: Field) -> Optional[str]:
        """`quiet_class`, a custom class recorded as opaque."""
        found = self.quiet_class(declared)
        if found is None:
            detail = f"{model.app}.{model.name}.{name}: {declared.class_()}"
            self.opaque.append(Opaque("field", detail, copy.deepcopy(declared.origin)))
        return found

    def constraint(
        self,
        table: str,
        kind: str,
        columns: list[str],
        name: Optional[str],
        options: dict[str, Any],
        origin: Origin,
        known: set[str],
    ) -> str:
        table_key = table_id(table)
        discriminator = name if name is not None else json_text(columns)
        identity = item_id("constraint", [table_key, kind, discriminator])
        data = {"table": table_key, "type": kind, "columns": list(columns), "databaseName": name, **options}
        label = name if name is not None else f"{kind} ({', '.join(columns)})"
        if self.entity("constraint", identity, label, data, origin):
            self.relationship("contains", table_key, identity, "", origin)
            for column in columns:
                if column in known:
                    self.relationship("constrains", identity, column_id(table, column), "", origin)
        return identity

    # Keys: a model's primary key, and the table and column a foreign key references.

    def declares_primary_key(self, model: Model) -> bool:
        """Whether `model` declares its primary key: a field with `primary_key=True`, or a composite key."""
        return any(
            flag(declared.call, "primary_key", False) or self.quiet_class(declared) == "CompositePrimaryKey"
            for _, declared in model.fields
        )

    def automatic_key(self, model: Model) -> bool:
        """Whether Django gives `model` its automatic `id` key: it declares no primary key and no field named `id`.
        Django never adds its own `id` beside a declared one, so an `id` whose call doesn't show `primary_key=True`
        (built by a function the migration imports) is the model's key, not a second `id` column."""
        return not self.declares_primary_key(model) and model.field("id") is None

    def primary_key(self, model: Model) -> tuple[str, Optional[str], Call]:
        """The model's primary key field: its column, class and call."""
        for name, declared in model.fields:
            if flag(declared.call, "primary_key", False):
                found = self.quiet_class(declared)
                return column_name(name, declared, found), found, declared.call
        declared = model.field("id")
        if declared is not None and not self.declares_primary_key(model):
            found = self.quiet_class(declared)
            return column_name("id", declared, found), found, declared.call
        return "id", "AutoField", implicit_key().call

    def target(self, model: Model, declared: Field, depth: int) -> Optional[Target]:
        """The table and column a key references, and the type its column takes."""
        to = declared.call.arg(0, "to")
        if to is None:
            return None
        referenced = reference(to, model.app, model.name, self.settings.swappable)
        if referenced is None:
            return None
        app, name = referenced
        label = f"{app}.{name}"
        swappable = swappable_setting(to)
        target = self.models.get((app, name))
        if target is None:
            contrib = CONTRIB.get((app, name))
            if contrib is None:
                return Target(label, None, "id", None, False, swappable)
            table, column, class_, length = contrib
            call = implicit_key().call
            if length is not None:
                call.kwargs.append(("max_length", Number(str(length))))
            database_type = _fields.related_type(class_, call, self.settings.backend)
            return Target(label, table, column, database_type, False, swappable)
        to_field = declared.call.kwarg("to_field")
        to_field = None if to_field is None else to_field.as_str()
        if to_field is None:
            column, class_, call = self.primary_key(target)
        else:
            named = target.field(to_field)
            if named is None:
                column, class_, call = "id", None, implicit_key().call
            else:
                class_ = self.quiet_class(named)
                column, call = column_name(to_field, named, class_), named.call
        if class_ is None:
            database_type = None
        elif _fields.is_foreign_key(class_) and depth < KEY_DEPTH:
            inner = self.target(target, Field(call, declared.origin), depth + 1)
            database_type = None if inner is None else inner.database_type
        else:
            database_type = _fields.related_type(class_, call, self.settings.backend)
        return Target(label, target.table(), column, database_type, True, swappable)

    def foreign_key(
        self,
        table: str,
        column: str,
        target: Target,
        enforced: bool,
        on_delete: Any,
        origin: Origin,
        known: set[str],
    ) -> None:
        kind = "foreign-key" if enforced else "relation"
        options = {
            "target": None if target.table is None else table_id(target.table),
            "targetModel": target.label,
            "references": [target.column],
            "databaseConstraint": enforced,
            "onDelete": on_delete,
        }
        if target.swappable is not None:
            options["swappable"] = target.swappable
        key = self.constraint(table, kind, [column], None, options, origin, known)
        if target.table is not None and target.read:
            self.relationship("references", key, table_id(target.table), "", origin)
            end = column_id(target.table, target.column)
            if end in self.ids:
                self.relationship(kind, column_id(table, column), end, key, origin)
        else:
            self.external.add(target.label)

    # Each model's table and columns, then its keys, indexes and constraints.

    def table(self, model: Model) -> None:
        """A model's table and its columns."""
        table = model.table()
        data = {
            "app": model.app,
            "model": f"{model.app}.{model.name}",
            "managed": model.managed,
            "autoCreated": False,
            "comment": None if model.comment is None else value(model.comment),
            "tablespace": model.tablespace,
        }
        self.entity("table", table_id(table), table, data, model.origin)
        known = self.columns.setdefault(table, set())
        fields = list(model.fields)
        if self.automatic_key(model):
            key = implicit_key()
            key.origin = copy.deepcopy(model.origin)
            fields.insert(0, ("id", key))
        if model.order_with_respect_to is not None:
            order = implicit_key()
            order.call.function = Name("django.db.models.IntegerField")
            order.call.kwargs = [("default", Number("0"))]
            order.origin = copy.deepcopy(model.origin)
            fields.append(("_order", order))
        implicit_id_key = not self.declares_primary_key(model)
        for name, declared in fields:
            class_ = self.class_(model, name, declared)
            if class_ in ("ManyToManyField", "CompositePrimaryKey"):
                continue
            column = column_name(name, declared, class_)
            data = column_data(table, name, declared, class_, self._database_type(model, declared, class_))
            if implicit_id_key and name == "id":
                data["primaryKey"] = True
                data["unique"] = True
            identity = column_id(table, column)
            self.entity("column", identity, column, data, declared.origin)
            self.relationship("contains", table_id(table), identity, "", declared.origin)
            known.add(column)

    def _database_type(self, model: Model, declared: Field, class_: Optional[str]) -> Optional[str]:
        """The column type of a field of the class `class_`: a key's its target's."""
        backend = self.settings.backend
        if class_ is None:
            return None
        if _fields.is_foreign_key(class_):
            target = self.target(model, declared, 0)
            return None if target is None else target.database_type
        if class_ == "GeneratedField":
            output = declared.call.kwarg("output_field")
            if not isinstance(output, Call):
                return None
            named = path(output.function)
            output_class = None if named is None else _fields.django_class(named)
            return None if output_class is None else _fields.database_type(output_class, output, backend)
        return _fields.database_type(class_, declared.call, backend)

    def keys(self, model: Model) -> None:
        """A model's keys, indexes and constraints, and its many-to-many tables."""
        table = model.table()
        known = set(self.columns[table])
        for name, declared in model.fields:
            self.field_keys(model, name, declared, known)
        # The automatic key, or a declared `id` that doesn't show it is the key: Django makes it the key.
        if not self.declares_primary_key(model):
            self.constraint(table, "primary-key", [self.column_of(model, "id")], None, {}, model.origin, known)
        for group, origin in model.unique_together:
            columns = [self.column_of(model, name) for name in group]
            self.constraint(table, "unique", columns, None, {}, origin, known)
        for group, origin in model.index_together:
            columns = [self.column_of(model, name) for name in group]
            self.constraint(table, "index", columns, None, {}, origin, known)
        for item in model.indexes:
            names = item.fields()
            columns = [self.column_of(model, name) for name in names]
            options = {
                "definition": definition(item.call),
                "orders": ["desc" if name.startswith("-") else "asc" for name in names],
            }
            self.constraint(table, "index", columns, item.name(), options, item.origin, known)
        for item in model.constraints:
            columns = [self.column_of(model, name) for name in item.fields()]
            class_ = (path(item.call.function) or "").rsplit(".", 1)[-1]
            kind = {"UniqueConstraint": "unique", "CheckConstraint": "check"}.get(class_, "constraint")
            options = {"definition": definition(item.call)}
            self.constraint(table, kind, columns, item.name(), options, item.origin, known)

    def column_of(self, model: Model, name: str) -> str:
        """A field name's column in `model`: the field's column, or the name itself when it already is one (`author_id`)
        or names no field."""
        name = name.lstrip("-")
        declared = model.field(name)
        return name if declared is None else column_name(name, declared, self.quiet_class(declared))

    def field_keys(self, model: Model, name: str, declared: Field, known: set[str]) -> None:
        """The keys a field declares: its primary key, uniqueness, index and foreign key."""
        table = model.table()
        class_ = self.quiet_class(declared)
        if class_ is None:
            return
        call = declared.call
        if class_ == "CompositePrimaryKey":
            columns = [self.column_of(model, arg.as_str()) for arg in call.args if arg.as_str() is not None]
            self.constraint(table, "primary-key", columns, None, {}, declared.origin, known)
            return
        if class_ == "ManyToManyField":
            self.through(model, name, declared)
            return
        column = column_name(name, declared, class_)
        primary_key = flag(call, "primary_key", False)
        unique = flag(call, "unique", class_ == "OneToOneField")
        if primary_key:
            self.constraint(table, "primary-key", [column], None, {}, declared.origin, known)
        elif unique:
            self.constraint(table, "unique", [column], None, {}, declared.origin, known)
        if flag(call, "db_index", _fields.is_foreign_key(class_)) and not unique and not primary_key:
            self.constraint(table, "index", [column], None, {}, declared.origin, known)
        if not _fields.is_foreign_key(class_):
            return
        target = self.target(model, declared, 0)
        if target is None:
            to = call.arg(0, "to")
            detail = f"{model.app}.{model.name}.{name}: {'' if to is None else render(to)}"
            self.opaque.append(Opaque("relation", detail, copy.deepcopy(declared.origin)))
            return
        on_delete = call.arg(1, "on_delete")
        on_delete = None if on_delete is None else value(on_delete)
        enforced = flag(call, "db_constraint", True)
        self.foreign_key(table, column, target, enforced, on_delete, declared.origin, known)

    def through(self, model: Model, name: str, declared: Field) -> None:
        """The table Django creates for a many-to-many field without a `through` model: `<table>_<field>`, keys to both
        models, unique together."""
        call = declared.call
        through_model = call.kwarg("through")
        if through_model is not None and not through_model.is_none():
            return
        table = model.table()
        db_table = call.kwarg("db_table")
        through = db_table.as_str() if db_table is not None and db_table.as_str() is not None else f"{table}_{name}"
        target = self.target(model, declared, 0)
        if target is None:
            to = call.arg(0, "to")
            detail = f"{model.app}.{model.name}.{name}: {'' if to is None else render(to)}"
            self.opaque.append(Opaque("relation", detail, copy.deepcopy(declared.origin)))
            return
        source = model.name.lower()
        target_name = target.label.rsplit(".", 1)[-1].lower()
        # Django tells the two keys apart by model name alone: `sales.Product` to `inventory.Product` is from_ and to_
        # too.
        if target_name == source:
            start, end = f"from_{source}_id", f"to_{source}_id"
        else:
            start, end = f"{source}_id", f"{target_name}_id"
        _, key_class, key_call = self.primary_key(model)
        source_type = self._source_type(model, key_class, key_call)
        # Its key is automatic, of the source model's automatic key class.
        id_class = key_class if key_class in AUTOMATIC_KEYS else "AutoField"
        origin = declared.origin
        tablespace = call.kwarg("db_tablespace")
        data = {
            "app": model.app,
            "model": f"{model.app}.{model.name}_{name}",
            "managed": model.managed,
            "autoCreated": True,
            "comment": None,
            "tablespace": None if tablespace is None else value(tablespace),
        }
        self.entity("table", table_id(through), through, data, origin)
        key_field = Field(
            Call(
                Name(f"django.db.models.{id_class}"),
                [],
                [("auto_created", Bool(True)), ("primary_key", Bool(True))],
                origin.line,
            ),
            copy.deepcopy(origin),
        )
        key_type = _fields.database_type(id_class, key_field.call, self.settings.backend)

        def foreign(label: str) -> Field:
            kwargs = [("to", Str(label)), ("on_delete", Name(CASCADE))]
            return Field(Call(Name("django.db.models.ForeignKey"), [], kwargs, origin.line), copy.deepcopy(origin))

        source_label = f"{model.app}.{model.name}"
        known: set[str] = set()
        for column, class_, made, database_type in (
            ("id", id_class, key_field, key_type),
            (start, "ForeignKey", foreign(source_label), source_type),
            (end, "ForeignKey", foreign(target.label), target.database_type),
        ):
            field_name = "id" if column == "id" else _without_suffix(column, "_id")
            data = column_data(through, field_name, made, class_, database_type)
            identity = column_id(through, column)
            self.entity("column", identity, column, data, origin)
            self.relationship("contains", table_id(through), identity, "", origin)
            known.add(column)
        self.columns[through] = set(known)
        self.constraint(through, "primary-key", ["id"], None, {}, origin, known)
        self.constraint(through, "unique", [start, end], None, {}, origin, known)
        enforced = flag(call, "db_constraint", True)
        cascade = {"callable": CASCADE}
        source_target = Target(source_label.lower(), table, self.primary_key(model)[0], None, True, None)
        for column, key_target in ((start, source_target), (end, target)):
            self.constraint(through, "index", [column], None, {}, origin, known)
            self.foreign_key(through, column, key_target, enforced, dict(cascade), origin, known)

    def _source_type(self, model: Model, key_class: Optional[str], key_call: Call) -> Optional[str]:
        """The type an automatic many-to-many table's key to `model` takes, whose key is of the class `key_class`."""
        if key_class is None:
            return None
        if not _fields.is_foreign_key(key_class):
            return _fields.related_type(key_class, key_call, self.settings.backend)
        key = next((declared for _, declared in model.fields if flag(declared.call, "primary_key", False)), None)
        target = None if key is None else self.target(model, key, 0)
        return None if target is None else target.database_type


def _without_suffix(text: str, suffix: str) -> str:
    """`text` without every `suffix` it ends with, as Rust's `trim_end_matches` takes them."""
    while suffix and text.endswith(suffix):
        text = text[: -len(suffix)]
    return text


def build(state: State, settings: Settings) -> Built:
    """The entities and relationships of `state`, the opaque content building them found (custom field classes,
    unresolved swappable relations) and the models outside the apps read that keys reference."""

    def swapped(model: Model) -> bool:
        if model.swappable is None:
            return False
        label = settings.swappable(model.swappable)
        return label is not None and label.lower() != f"{model.app}.{model.name}".lower()

    models = {key: state.models[key] for key in sorted(state.models) if not state.models[key].proxy}
    models = {key: model for key, model in models.items() if not swapped(model)}
    builder = _Builder(settings, models)
    # Tables and columns first, so every key can find the column it references.
    for model in models.values():
        builder.table(model)
    for model in models.values():
        builder.keys(model)
    return Built(builder.entities, builder.relationships, builder.opaque, sorted(builder.external))

