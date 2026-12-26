"""How the state replays Django's operations, as `state_forwards` does: on a model's fields, indexes and constraints, the
database's extensions, and the operations that hold others or code."""

from __future__ import annotations

import copy
from typing import TYPE_CHECKING

from ._model_replays import ModelReplays
from ._records import Item, Model, Origin, field_of, strings, text
from .python import Call, List, Name, Str, render

if TYPE_CHECKING:
    from .state import Op

# The extension each of PostgreSQL's named extension operations creates.
_EXTENSIONS = {
    "BloomExtension": "bloom",
    "BtreeGinExtension": "btree_gin",
    "BtreeGistExtension": "btree_gist",
    "CITextExtension": "citext",
    "CryptoExtension": "pgcrypto",
    "HStoreExtension": "hstore",
    "TrigramExtension": "pg_trgm",
    "UnaccentExtension": "unaccent",
}



class Replays(ModelReplays):
    """The replays of Django's operations, the `State`'s own: each applies an `Op` to the state."""

    models: dict[tuple[str, str], Model]
    notes: list[str]

    # Operations on a model's fields.

    def add_field(self, op: Op) -> None:
        call = op.call
        name = text(call.arg(1, "name"))
        if name is None:
            return
        new = field_of(call.arg(2, "field"), op.origin)
        if new is None:
            return
        # A default that isn't preserved only filled existing rows.
        preserve = call.kwarg("preserve_default")
        if preserve is not None and preserve.as_bool() is False:
            new.call.kwargs = [(key, value) for key, value in new.call.kwargs if key != "default"]
        model = self.model(op.app, call.arg(0, "model_name"), op.origin, op.kind)
        if model is None:
            return
        for index, (named, _) in enumerate(model.fields):
            if named == name:
                model.fields[index] = (named, new)
                return
        model.fields.append((name, new))

    def remove_field(self, op: Op) -> None:
        name = text(op.call.arg(1, "name"))
        if name is None:
            return
        model = self.model(op.app, op.call.arg(0, "model_name"), op.origin, op.kind)
        if model is not None:
            model.fields = [(named, declared) for named, declared in model.fields if named != name]

    def rename_field(self, op: Op) -> None:
        call = op.call
        old, new = text(call.arg(1, "old_name")), text(call.arg(2, "new_name"))
        if old is None or new is None:
            return
        model = self.model(op.app, call.arg(0, "model_name"), op.origin, op.kind)
        if model is None:
            return
        model.fields = [(new if named == old else named, declared) for named, declared in model.fields]

        def rename(names: list[str]) -> list[str]:
            return [new if name == old else f"-{new}" if name == f"-{old}" else name for name in names]

        for groups in (model.unique_together, model.index_together):
            for index, (group, origin) in enumerate(groups):
                groups[index] = (rename(group), origin)
        for item in [*model.indexes, *model.constraints]:
            fields = item.fields()
            if not fields:
                continue
            renamed = List([Str(name) for name in rename(fields)])
            item.call.kwargs = [
                (key, copy.deepcopy(renamed) if key == "fields" else value) for key, value in item.call.kwargs
            ]
        if model.order_with_respect_to == old:
            model.order_with_respect_to = new

    # Operations on a model's indexes and constraints, and the database's extensions.

    def add_item(self, op: Op) -> None:
        call = op.call
        position = 2 if op.kind == "AlterConstraint" else 1
        key = "index" if "Index" in op.kind else "constraint"
        declared = call.arg(position, key)
        if not isinstance(declared, Call):
            return
        item = Item(copy.deepcopy(declared), Origin(op.origin.path, declared.line))
        model = self.model(op.app, call.arg(0, "model_name"), op.origin, op.kind)
        if model is None:
            return
        listed = model.indexes if key == "index" else model.constraints
        if op.kind == "AlterConstraint":
            listed[:] = [existing for existing in listed if existing.name() != item.name()]
        listed.append(item)

    def remove_item(self, op: Op) -> None:
        name = text(op.call.arg(1, "name"))
        model = self.model(op.app, op.call.arg(0, "model_name"), op.origin, op.kind)
        if model is None:
            return
        listed = model.indexes if "Index" in op.kind else model.constraints
        listed[:] = [item for item in listed if item.name() != name]

    def rename_index(self, op: Op) -> None:
        call, origin = op.call, op.origin
        new = text(call.arg(1, "new_name"))
        old = text(call.arg(2, "old_name"))
        old_fields = call.kwarg("old_fields")
        model = self.model(op.app, call.arg(0, "model_name"), origin, op.kind)
        if model is None:
            return
        if old is not None:
            for item in model.indexes:
                if item.name() == old:
                    item.call.kwargs = [
                        (key, Str(new or "") if key == "name" else value) for key, value in item.call.kwargs
                    ]
        elif old_fields is not None:
            fields = strings(old_fields)
            # An unnamed index_together group becomes a named index.
            model.index_together = [(group, at) for group, at in model.index_together if group != fields]
            index = Call(
                Name("django.db.models.Index"),
                [],
                [("fields", List([Str(name) for name in fields])), ("name", Str(new or ""))],
                origin.line,
            )
            model.indexes.append(Item(index, copy.deepcopy(origin)))

    def create_extension(self, op: Op) -> None:
        name = text(op.call.arg(0, "name"))
        if name is not None:
            self.extensions.append((name, copy.deepcopy(op.origin)))

    def named_extension(self, op: Op) -> None:
        self.extensions.append((_EXTENSIONS.get(op.kind, "unaccent"), copy.deepcopy(op.origin)))

    # Operations that hold others, and code.

    def separate(self, op: Op) -> None:
        """`SeparateDatabaseAndState`: its state operations, as the state sees them."""
        listed = op.call.arg(1, "state_operations")
        for operation in (None if listed is None else listed.items()) or []:
            op.apply(self, operation)

    def run_sql(self, op: Op) -> None:
        """`RunSQL`: its SQL, listed in `metadata.opaque`, and the state operations it declares."""
        sql = op.call.arg(0, "sql")
        if sql is None:
            detail = ""
        elif isinstance(sql, Str):
            detail = sql.value.strip()
        else:
            detail = render(sql)
        self.add_opaque("RunSQL", detail, copy.deepcopy(op.origin))
        listed = op.call.kwarg("state_operations")
        for operation in (None if listed is None else listed.items()) or []:
            op.apply(self, operation)

    def run_python(self, op: Op) -> None:
        """`RunPython`: its code, listed in `metadata.opaque`."""
        code = op.call.arg(0, "code")
        self.add_opaque("RunPython", "" if code is None else render(code), copy.deepcopy(op.origin))
