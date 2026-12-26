"""How the state replays Django's operations on models, as `state_forwards` does: creating, deleting and renaming them,
and altering their options."""

from __future__ import annotations

import copy
from typing import TYPE_CHECKING, Optional

from ._records import Item, Model, Origin, calls, field_of, reference, text, together
from ._swappable import swappable_setting
from .python import Dict, Expr, Str

if TYPE_CHECKING:
    from .state import Op


def _dict_option(options: Optional[Expr], key: str) -> Optional[Expr]:
    """The value `options`, a dict literal, gives `key`."""
    if not isinstance(options, Dict):
        return None
    return next((value for name, value in options.pairs if name.as_str() == key), None)


class ModelReplays:
    """The replays of Django's operations on models, the `State`'s own: each applies an `Op` to the state."""

    models: dict[tuple[str, str], Model]
    notes: list[str]

    # Operations on models: creating, deleting and renaming them, and altering their options.

    def create_model(self, op: Op) -> None:
        call = op.call
        name = text(call.arg(0, "name"))
        if name is None:
            return
        options = call.arg(2, "options")

        def option(key: str) -> Optional[Expr]:
            return _dict_option(options, key)

        fields = []
        listed = call.arg(1, "fields")
        for pair in (None if listed is None else listed.items()) or []:
            parts = pair.items()
            if parts is not None and len(parts) == 2 and isinstance(parts[0], Str):
                declared = field_of(parts[1], op.origin)
                if declared is not None:
                    fields.append((parts[0].value, declared))
        swappable = option("swappable")
        managed = option("managed")
        proxy = option("proxy")
        model = Model(
            app=op.app,
            name=name,
            fields=fields,
            origin=copy.deepcopy(op.origin),
            db_table=text(option("db_table")),
            comment=copy.deepcopy(option("db_table_comment")),
            tablespace=text(option("db_tablespace")),
            managed=_flag(managed, True),
            proxy=_flag(proxy, False),
            swappable=_swappable(swappable),
            order_with_respect_to=text(option("order_with_respect_to")),
            unique_together=[(group, copy.deepcopy(op.origin)) for group in together(option("unique_together"))],
            index_together=[(group, copy.deepcopy(op.origin)) for group in together(option("index_together"))],
            indexes=[Item(item, Origin(op.origin.path, item.line)) for item in calls(option("indexes"))],
            constraints=[Item(item, Origin(op.origin.path, item.line)) for item in calls(option("constraints"))],
        )
        self.models[(op.app, name.lower())] = model

    def delete_model(self, op: Op) -> None:
        name = text(op.call.arg(0, "name"))
        if name is not None:
            self.models.pop((op.app, name.lower()), None)

    def rename_model(self, op: Op) -> None:
        app, call, origin = op.app, op.call, op.origin
        old, new = text(call.arg(0, "old_name")), text(call.arg(1, "new_name"))
        if old is None or new is None:
            return
        model = self.models.pop((app, old.lower()), None)
        if model is None:
            self.notes.append(
                f"{origin.path}:{origin.line}: RenameModel names {app}.{old.lower()}, which no earlier migration creates"
            )
            return
        model.name = new
        self.models[(app, new.lower())] = model
        # Relations to the model now name it by its new name.
        before, after = (app, old.lower()), f"{app}.{new.lower()}"
        for each in self.models.values():
            for _, declared in each.fields:
                kwargs = declared.call.kwargs
                for index, (key, value) in enumerate(kwargs):
                    if key in ("to", "through") and reference(value, each.app, each.name, op.swappable) == before:
                        kwargs[index] = (key, Str(after))
                args = declared.call.args
                if args and reference(args[0], each.app, each.name, op.swappable) == before:
                    args[0] = Str(after)

    def alter_table(self, op: Op) -> None:
        table = text(op.call.arg(1, "table"))
        model = self.model(op.app, op.call.arg(0, "name"), op.origin, op.kind)
        if model is not None:
            model.db_table = table

    def alter_table_comment(self, op: Op) -> None:
        comment = op.call.arg(1, "table_comment")
        model = self.model(op.app, op.call.arg(0, "name"), op.origin, op.kind)
        if model is not None:
            model.comment = None if comment is None or comment.is_none() else copy.deepcopy(comment)

    def alter_options(self, op: Op) -> None:
        managed = _dict_option(op.call.arg(1, "options"), "managed")
        model = self.model(op.app, op.call.arg(0, "name"), op.origin, op.kind)
        if model is not None:
            model.managed = _flag(managed, True)

    def alter_together(self, op: Op) -> None:
        unique = op.kind == "AlterUniqueTogether"
        key = "unique_together" if unique else "index_together"
        groups = [(group, copy.deepcopy(op.origin)) for group in together(op.call.arg(1, key))]
        model = self.model(op.app, op.call.arg(0, "name"), op.origin, op.kind)
        if model is None:
            return
        if unique:
            model.unique_together = groups
        else:
            model.index_together = groups

    def alter_order(self, op: Op) -> None:
        named = text(op.call.arg(1, "order_with_respect_to"))
        model = self.model(op.app, op.call.arg(0, "name"), op.origin, op.kind)
        if model is not None:
            model.order_with_respect_to = named


def _swappable(value: Optional[Expr]) -> Optional[str]:
    """The swappable setting a model's `swappable` option names: as a string, or as swapper reads one."""
    if value is None:
        return None
    text = value.as_str()
    return text if text is not None else swappable_setting(value)


def _flag(value: Optional[Expr], default: bool) -> bool:
    flag = None if value is None else value.as_bool()
    return default if flag is None else flag
