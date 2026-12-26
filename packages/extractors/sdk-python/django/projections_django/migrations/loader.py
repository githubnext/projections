"""An app's committed migrations, and the order Django applies them in to a new database: each after its dependencies
(and before the migrations its `run_before` names), with a squashed migration in place of those it replaces."""

from __future__ import annotations

from dataclasses import dataclass, field
from typing import Optional

from . import _lists
from ._lex import ReadError
from ._resolve import Resolver, resolve
from ._swappable import Models, model_label, path, setting
from ._swappable import dependency as _swapper_dependency
from .python import Call, Expr, List, Str, Tuple, parse, render

__all__ = ["App", "Dependency", "Migration", "order", "path", "read", "resolve", "setting"]

# The migration names that stand for an app's first and latest migrations.
_FIRST = "__first__"
_LATEST = "__latest__"


@dataclass
class App:
    """A Django app with migrations: its label and the directory its `migrations/` package is in."""

    label: str
    directory: str

    def package(self) -> str:
        """The app's Python package, as its directory names it."""
        return self.directory.replace("/", ".")


@dataclass(frozen=True, order=True)
class Dependency:
    """A migration another names: `migration` (`app`, `name`), or the app's `first` or `latest`."""

    kind: str
    app: str
    name: Optional[str] = None

    @classmethod
    def migration(cls, app: str, name: str) -> Dependency:
        return cls("migration", app, name)

    @classmethod
    def first(cls, app: str) -> Dependency:
        return cls("first", app)

    @classmethod
    def latest(cls, app: str) -> Dependency:
        return cls("latest", app)


@dataclass
class Migration:
    """A migration: its app's label, name, file and the line of its `Migration` class, what it depends on, replaces and
    runs before, its operations (every name resolved through the module's imports), and why they couldn't be read
    statically, when they couldn't."""

    app: str
    name: str
    path: str
    line: int
    dependencies: list[Dependency] = field(default_factory=list)
    replaces: list[tuple[str, str]] = field(default_factory=list)
    run_before: list[tuple[str, str]] = field(default_factory=list)
    operations: list[Expr] = field(default_factory=list)
    unresolved: Optional[str] = None


def read(app: App, name: str, file: str, source: str, swappable: Models, notes: list[str]) -> Optional[Migration]:
    """Reads the migration `name` of `app` from `source`, at `file`. A module without a `Migration` class isn't a
    migration: `None`. What can't be read statically (an operations list built by code, a dependency that isn't a pair)
    is passed over with a note in `notes`, never failing the migration. `ReadError` for Python it can't read."""
    try:
        module = parse(source, file, f"{app.package()}.migrations")
    except RecursionError:
        raise ReadError(f"{file}:1: an expression nests too deeply") from None
    cls = next((cls for cls in module.classes if cls.name == "Migration"), None)
    if cls is None:
        return None
    # One budget for the whole migration's helpers.
    resolver = Resolver(module)

    def listed(key: str) -> list[Expr]:
        value = cls.get(key)
        return [] if value is None else _lists.read(value, module, cls.line)

    def passed_over(key: str, reason: object) -> str:
        return f"{file}:{cls.line}: {key} can't be read without running Python: {reason}"

    def pairs(key: str) -> list[tuple[str, str]]:
        try:
            items = listed(key)
        except _lists.Unreadable as reason:
            notes.append(f"{passed_over(key, reason)}; it is passed over")
            items = []
        read_pairs = []
        for item in items:
            parts = item.items()
            if parts is not None and len(parts) == 2 and all(isinstance(part, Str) for part in parts):
                read_pairs.append((parts[0].value, parts[1].value))
            else:
                notes.append(
                    f"{file}:{cls.line}: {key} lists {render(item)}, not an (app, migration) pair; it is passed over"
                )
        return read_pairs

    replaces = pairs("replaces")
    run_before = pairs("run_before")
    try:
        dependencies_listed = listed("dependencies")
    except _lists.Unreadable as reason:
        notes.append(f"{passed_over('dependencies', reason)}; they are passed over")
        dependencies_listed = []
    dependencies = []
    for item in dependencies_listed:
        resolved = resolver.resolve(item)
        if _skipped(resolved, swappable):
            continue
        dependency = _dependency(resolved, swappable)
        if dependency is not None:
            dependencies.append(dependency)
        else:
            notes.append(
                f"{file}:{cls.line}: dependencies lists {render(resolved)}, not an (app, migration) pair; it is passed "
                "over"
            )
    try:
        operations = [resolver.resolve(item) for item in listed("operations")]
        unresolved = None
    except _lists.Unreadable as reason:
        notes.append(f"{passed_over('operations', reason)}; none of its operations apply, and it is listed in metadata.opaque")
        operations, unresolved = [], str(reason)
    return Migration(app.label, name, file, cls.line, dependencies, replaces, run_before, operations, unresolved)


def _swappable_dependency(item: Expr) -> bool:
    """Whether `item` is `migrations.swappable_dependency(…)`."""
    return isinstance(item, Call) and (path(item.function) or "").endswith("swappable_dependency")


def _skipped(item: Expr, swappable: Models) -> bool:
    """Whether a dependency is passed over without a note: `migrations.swappable_dependency` of a model no input names."""
    if not _swappable_dependency(item):
        return False
    model = model_label(item.args[0], swappable) if item.args else None
    return model is None or "." not in model


def _dependency(item: Expr, swappable: Models) -> Optional[Dependency]:
    """The migration a resolved item of `dependencies` names."""
    if isinstance(item, (Tuple, List)):
        parts = item.elements
        if len(parts) != 2 or not all(isinstance(part, Str) for part in parts):
            return None
        app, name = parts[0].value, parts[1].value
        if name == _FIRST:
            return Dependency.first(app)
        if name == _LATEST:
            return Dependency.latest(app)
        return Dependency.migration(app, name)
    # `migrations.swappable_dependency(settings.AUTH_USER_MODEL)`: the first migration of the model's app.
    if _swappable_dependency(item):
        model = model_label(item.args[0], swappable)
        return Dependency.first(model.split(".", 1)[0])
    # `swapper.dependency("app", "Model")`: the first migration of the model's app, or the version it names.
    if isinstance(item, Call) and path(item.function) == "swapper.dependency":
        return _swapper_dependency(item, swappable)
    return None


def order(migrations: list[Migration], notes: list[str]) -> list[Migration]:
    """The migrations in the order they apply to a new database, and what was passed over (a dependency on a migration
    the app doesn't have). Each squashed migration stands in for those it replaces. `ValueError` on a cycle."""
    by_key: dict[tuple[str, str], Migration] = {}
    for migration in migrations:
        by_key[(migration.app, migration.name)] = migration
    # A squashed migration replaces its migrations, which may themselves be squashed.
    replaced: dict[tuple[str, str], tuple[str, str]] = {}
    for squash in sorted(by_key):
        for target in by_key[squash].replaces:
            replaced[target] = squash

    def replacement(target: tuple[str, str]) -> tuple[str, str]:
        current = target
        seen = set()
        while current in replaced:
            if current in seen:
                break
            seen.add(current)
            current = replaced[current]
        return current

    # A new database applies the squashed migration (which is read, as it declares what it replaces), not those.
    by_key = {key: migration for key, migration in by_key.items() if key not in replaced}
    apps = {app for app, _ in by_key}
    # Edges from each migration to those it depends on, within the apps read.
    depends: dict[tuple[str, str], set[tuple[str, str]]] = {key: set() for key in by_key}
    direct: list[tuple[tuple[str, str], Dependency]] = []
    for key in sorted(by_key):
        migration = by_key[key]
        for dependency in migration.dependencies:
            direct.append((key, dependency))
        for target in migration.run_before:
            target = replacement(target)
            if target in by_key and target != key:
                depends[target].add(key)

    def in_app(app: str) -> tuple[list[tuple[str, str]], list[tuple[str, str]]]:
        """An app's first migrations, those with no dependency in the app, and its latest, those nothing in it depends
        on."""
        own = [key for key in sorted(by_key) if key[0] == app]
        roots = [key for key in own if all(dependency[0] != app for dependency in depends[key])]
        leaves = [key for key in own if not any(key in depends[other] for other in own)]
        return roots, leaves

    # Dependencies on named migrations first, so `__first__` and `__latest__` see the app's own order.
    direct.sort(key=lambda pair: pair[1].kind != "migration")
    pending = []
    for key, dependency in direct:
        if dependency.kind != "migration":
            pending.append((key, dependency))
            continue
        target = replacement((dependency.app, dependency.name))
        if target in by_key:
            if target != key:
                depends[key].add(target)
        elif dependency.app in apps:
            notes.append(
                f"{by_key[key].path} depends on {dependency.app}.{dependency.name}, which the app doesn't have"
            )
    for key, dependency in pending:
        if dependency.app not in apps or dependency.app == key[0]:
            continue
        roots, leaves = in_app(dependency.app)
        # As Django's loader, the app's first root or leaf.
        targets = roots if dependency.kind == "first" else leaves
        if targets:
            depends[key].add(targets[0])
    # Kahn's algorithm, taking the first ready migration by app and name.
    ordered = []
    remaining = sorted(depends)
    while remaining:
        index = next((index for index, key in enumerate(remaining) if not depends[key]), None)
        if index is None:
            cycle = ", ".join(f"{app}.{name}" for app, name in remaining)
            raise ValueError(f"The migrations' dependencies form a cycle among {cycle}")
        ready = remaining.pop(index)
        for key in remaining:
            depends[key].discard(ready)
        ordered.append(by_key.pop(ready))
    return ordered
