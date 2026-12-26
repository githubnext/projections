"""The project state the migrations build, operation by operation, as Django's own `state_forwards` builds it: each
model's fields and options."""

from __future__ import annotations

import copy
from dataclasses import dataclass
from typing import TYPE_CHECKING, Callable, Optional

from ._lex import ReadError
from ._records import Field, Item, Model, Opaque, Origin, reference, text
from ._replays import Replays
from ._swappable import Models, path
from .python import Call, Dict, Expr, List, Set, Starred, Tuple, render

if TYPE_CHECKING:
    from .loader import Migration

__all__ = [
    "Field",
    "Item",
    "Model",
    "Op",
    "Opaque",
    "Operation",
    "Operations",
    "Origin",
    "State",
    "reference",
]


#: How a declaration replays an operation into the state; what it raises fails the extraction.
Operation = Callable[["State", "Op"], None]


@dataclass
class Op:
    """An operation as a declaration reads it: its call (every name resolved through the migration's imports), the
    migration and its app, where it is, and what the replay resolves names with."""

    #: The app label of the migration it is in.
    app: str
    #: The operation's class name for one of Django's, else its dotted path.
    kind: str
    #: The call that makes the operation: its arguments and line.
    call: Call
    #: Where it is: the migration file and the call's line.
    origin: Origin
    #: The model a swappable setting (`AUTH_USER_MODEL`) names.
    swappable: Models
    #: The migration it is in.
    migration: Migration
    #: The operations the replay reads with, for the operations this one stands for.
    operations: Operations

    def apply(self, state: State, expr: Expr) -> None:
        """Replays `expr`, an operation this one holds or stands for (`SeparateDatabaseAndState`'s), as part of the same
        migration."""
        state.operation(self.migration, expr, self.swappable, self.operations)

    def expand(self, state: State, python: str) -> None:
        """Replays the Django operations `python` (a list's items, as a migration writes them, with `migrations` and
        `models` imported from `django.db`) at this operation's line: what a project's own operation stands for. Python
        that isn't a list of operations raises `ReadError`."""
        from .loader import App, read  # noqa: PLC0415 - the loader reads the operations the state replays

        source = (
            "from django.db import migrations, models\n\nclass Migration(migrations.Migration):\n    operations = [\n"
            f"{python}\n    ]\n"
        )
        notes: list[str] = []
        expanded = read(App(self.app, self.app), self.migration.name, self.origin.path, source, self.swappable, notes)
        if expanded is None:
            raise ReadError(f"{self.origin.path}:{self.origin.line}: {self.kind} expands to no operations")
        if expanded.unresolved is not None:
            raise ReadError(
                f"{self.origin.path}:{self.origin.line}: {self.kind} expands to operations that can't be read: "
                f"{expanded.unresolved}"
            )
        for expr in expanded.operations:
            self.apply(state, _at_line(expr, self.origin.line))


def _at_line(expr: Expr, line: int) -> Expr:
    """`expr` with every call in it at `line`: what an operation stands for is where the operation is."""

    def all_of(items: list[Expr]) -> list[Expr]:
        return [_at_line(item, line) for item in items]

    if isinstance(expr, Call):
        kwargs = [(key, _at_line(value, line)) for key, value in expr.kwargs]
        return Call(_at_line(expr.function, line), all_of(expr.args), kwargs, line)
    if isinstance(expr, (List, Tuple, Set)):
        return type(expr)(all_of(expr.elements))
    if isinstance(expr, Dict):
        return Dict([(_at_line(key, line), _at_line(value, line)) for key, value in expr.pairs])
    if isinstance(expr, Starred):
        return Starred(_at_line(expr.item, line))
    return copy.deepcopy(expr)


# Django's operations and its PostgreSQL extensions', each with how `state_forwards` applies it.
_DJANGO = (
    (("CreateModel",), "create_model"),
    (("DeleteModel",), "delete_model"),
    (("RenameModel",), "rename_model"),
    (("AlterModelTable",), "alter_table"),
    (("AlterModelTableComment",), "alter_table_comment"),
    (("AlterModelOptions",), "alter_options"),
    (("AlterUniqueTogether", "AlterIndexTogether"), "alter_together"),
    (("AlterOrderWithRespectTo",), "alter_order"),
    (("AddField", "AlterField"), "add_field"),
    (("RemoveField",), "remove_field"),
    (("RenameField",), "rename_field"),
    (("AddIndex", "AddIndexConcurrently", "AddConstraint", "AddConstraintNotValid", "AlterConstraint"), "add_item"),
    (("RemoveIndex", "RemoveIndexConcurrently", "RemoveConstraint"), "remove_item"),
    (("RenameIndex",), "rename_index"),
    (("CreateExtension",), "create_extension"),
    (
        (
            "BloomExtension",
            "BtreeGinExtension",
            "BtreeGistExtension",
            "CITextExtension",
            "CryptoExtension",
            "HStoreExtension",
            "TrigramExtension",
            "UnaccentExtension",
        ),
        "named_extension",
    ),
    # Options of the ORM, not the schema, and operations that change no table.
    (("AlterModelManagers", "ValidateConstraint", "CreateCollation", "RemoveCollation"), None),
    (("SeparateDatabaseAndState",), "separate"),
    (("RunSQL",), "run_sql"),
    (("RunPython",), "run_python"),
)

def _ignored(state: State, op: Op) -> None:
    """An operation that changes no table."""


class Operations:
    """The operations a migration's calls are replayed with: Django's by their class names, a project's own or another
    library's by their dotted paths (`shop.migrations.operations.CreateAuditTrigger`). One it lacks is listed in
    `metadata.opaque`."""

    def __init__(self) -> None:
        self._operations: dict[str, Operation] = {}

    @classmethod
    def django(cls) -> Operations:
        """Django's operations and its PostgreSQL extensions', as `state_forwards` applies them."""
        operations = cls()
        for names, method in _DJANGO:
            replay = _ignored if method is None else getattr(State, method)
            for name in names:
                operations.define(name, replay)
        return operations

    def define(self, name: str, operation: Operation) -> Operations:
        """Defines the operation `name` (a Django class name, or a dotted path), replacing any it had."""
        self._operations[name] = operation
        return self

    def remove(self, name: str) -> Operations:
        """Removes the operation `name`, so its uses are listed in `metadata.opaque`."""
        self._operations.pop(name, None)
        return self

    def get(self, name: str) -> Optional[Operation]:
        """The operation `name`, if it has one."""
        return self._operations.get(name)

    def names(self) -> list[str]:
        """The names of its operations, in byte order."""
        return sorted(self._operations)


def _operation(call: Call) -> Optional[str]:
    """The operation a call makes: its class name, when Django or its PostgreSQL extensions define it."""
    named = path(call.function)
    if named is None or "." not in named:
        return None
    module, name = named.rsplit(".", 1)
    if module in ("django.db.migrations", "django.db.migrations.operations", "django.contrib.postgres.operations"):
        return name
    if module.startswith("django.db.migrations.operations."):
        return name
    return None


class State(Replays):
    """What the migrations build: the models by app label and lowercased name, what wasn't replayed (SQL, Python code,
    operations the replay doesn't know), the database extensions migrations create, and notes on operations that name
    a model the state doesn't have."""

    def __init__(self) -> None:
        #: Models by `(app label, lowercased name)`.
        self.models: dict[tuple[str, str], Model] = {}
        #: What wasn't replayed: SQL, Python code, operations the replay doesn't know.
        self.opaque: list[Opaque] = []
        #: The database extensions migrations create, each with where.
        self.extensions: list[tuple[str, Origin]] = []
        #: Operations that name a model or field the state doesn't have.
        self.notes: list[str] = []
        # The first error a project's operation raised, which fails the migration's replay.
        self._failure: Optional[Exception] = None

    def add_opaque(self, kind: str, detail: str, origin: Origin) -> None:
        """Lists `detail` of `kind` at `origin` in `metadata.opaque`: what the replay doesn't interpret."""
        self.opaque.append(Opaque(kind, detail, origin))

    def model(self, app: str, name: Optional[Expr], origin: Origin, operation: str) -> Optional[Model]:
        """The model `name` of `app` names, noting an operation on one no earlier migration creates."""
        named = text(name)
        if named is None:
            return None
        key = (app, named.lower())
        if key not in self.models:
            self.notes.append(
                f"{origin.path}:{origin.line}: {operation} names {app}.{named.lower()}, which no earlier migration creates"
            )
        return self.models.get(key)

    def apply(self, migration: Migration, swappable: Models, operations: Operations) -> None:
        """Applies every operation of `migration`, each with the operation of its name in `operations`; raises the first
        error a project's operation raised, after them all."""
        if migration.unresolved is not None:
            self.add_opaque("operations", migration.unresolved, Origin(migration.path, migration.line))
        self._failure = None
        for operation in migration.operations:
            self.operation(migration, operation, swappable, operations)
        failure, self._failure = self._failure, None
        if failure is not None:
            raise failure

    def operation(self, migration: Migration, expr: Expr, swappable: Models, operations: Operations) -> None:
        """Replays one operation of `migration`. An operation `operations` lacks is listed in `metadata.opaque`."""
        if not isinstance(expr, Call):
            # A name or expression: an operation built elsewhere in the module.
            self.add_opaque("operation", render(expr), Origin(migration.path, migration.line))
            return
        origin = Origin(migration.path, expr.line)
        # Django's operations by their class name, when the call is Django's; any other by its dotted path, so a
        # migration's own class that shares a name with one of Django's (`AddField`) is never replayed as Django's.
        kind = _operation(expr)
        if kind is None:
            named = path(expr.function)
            kind = named if named is not None and "." in named else None
        replay = None if kind is None else operations.get(kind)
        if replay is None:
            self.add_opaque("operation", render(expr.function), origin)
            return
        op = Op(migration.app, kind, expr, origin, swappable, migration, operations)
        try:
            replay(self, op)
        except Exception as error:  # noqa: BLE001 - the first error fails the migration's replay, after the rest
            if self._failure is None:
                self._failure = error

