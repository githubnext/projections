"""The pipeline an extractor library runs (.decisions/0209): named stages over one shared context, which a team composes
with stages of its own (`before`, `after`, `replace`, `without`), the guarantees its stages need and give (.decisions/0231)
and the graph the stages add items to. The TypeScript, Rust, Go and C# SDKs have the same pipeline, with the same names
and messages."""

from __future__ import annotations

import copy
import json
import re
import weakref
from collections import namedtuple
from collections.abc import Callable, Iterable, Mapping
from dataclasses import dataclass
from typing import Any, Generic, TypeVar

from ._canonical import canonical_json
from ._extraction import _sort_key
from ._messages import _say
from ._words import STAGE_FAILED, _message

Analysis = TypeVar("Analysis")
Step = TypeVar("Step")

#: A namespace or a stage's own name: lowercase words joined by hyphens, starting with a letter (`soft-delete`).
_NAME = re.compile(r"[a-z][a-z0-9]*(?:-[a-z0-9]+)*\Z")
# The fields an item may have besides the ones its kind needs, as the extraction's schema names them.
_ENTITY_FIELDS = ("id", "kind", "label", "data", "evidence", "confidence", "previousIds")
_RELATIONSHIP_FIELDS = ("id", "kind", "from", "to", "label", "data", "evidence", "confidence", "previousIds")


def stage_names(namespace: str, **keys: str) -> Any:
    """An extractor's stage names, to export as constants: each of `keys` under `namespace`, so
    `stage_names("prisma", TABLES="tables").TABLES` is `"prisma/tables"`. A name is the extractor's namespace, a slash
    and the stage's own name; names are public API, and the namespace keeps two extractors' stages apart when a
    pipeline composes both. Fails on a namespace or key that isn't lowercase words joined by hyphens."""
    if not isinstance(namespace, str) or not _NAME.match(namespace):
        raise ValueError(f"Invalid stage namespace {json.dumps(namespace)}")
    for constant, key in keys.items():
        if not isinstance(key, str) or not _NAME.match(key):
            raise ValueError(f"Invalid stage name {json.dumps(key)} for {constant}")
    names = namedtuple("StageNames", list(keys))  # noqa: PYI024 - its fields are the caller's constants
    return names(**{constant: f"{namespace}/{key}" for constant, key in keys.items()})


def guarantee(extractor: str, name: str) -> str:
    """The guarantee `name` of `extractor` (decision 0231): `<extractor>/guarantee/<name>`, so
    `guarantee("typescript-public-api", "internal-stripped")` is `"typescript-public-api/guarantee/internal-stripped"`,
    which never equals a stage's name. Fails, with the SDK contract's words, when either isn't lowercase words joined by
    hyphens, starting with a letter."""
    if not isinstance(extractor, str) or not isinstance(name, str) or not _NAME.match(extractor) or not _NAME.match(name):
        raise ValueError(_say("guarantee_name", extractor=extractor, name=name))
    return f"{extractor}/guarantee/{name}"


def guarantees(extractor: str, **keys: str) -> Any:
    """An extractor's guarantees, to export as constants beside its stage names: each of `keys` under `extractor`, so
    `guarantees("prisma", TABLES_READ="tables-read").TABLES_READ` is `"prisma/guarantee/tables-read"`. Name each for the
    state it promises (`tables-read`, not `tables`), and document what holds once it's given. Fails, with the SDK
    contract's words, on an extractor or name that isn't lowercase words joined by hyphens, even with no names."""
    # Checked on its own, so an extractor with no guarantees yet is still checked; the message then names no guarantee.
    if not isinstance(extractor, str) or not _NAME.match(extractor):
        raise ValueError(_say("guarantee_name", extractor=extractor, name=""))
    values = {constant: guarantee(extractor, key) for constant, key in keys.items()}
    names = namedtuple("Guarantees", list(keys))  # noqa: PYI024 - its fields are the caller's constants
    return names(**values)


class Namespace:
    """An extractor's prefix for the IDs it adds; built-ins reserve their own prefixes."""

    def __init__(self, name: str, reserved: Iterable[str] = ()) -> None:
        """The namespace `name`; fails when it isn't lowercase words joined by hyphens, or is one of `reserved`."""
        if not isinstance(name, str) or not _NAME.match(name):
            raise ValueError(f"Invalid namespace {json.dumps(name)}")
        if name in tuple(reserved):
            raise ValueError(f"Namespace {json.dumps(name)} is reserved by the built-in")
        self.name = name

    def id(self, key: str) -> str:
        """The ID `<namespace>:<key>`; fails on an empty key."""
        if not isinstance(key, str) or not key:
            raise ValueError(f"Namespace {self.name} needs a nonempty key")
        return f"{self.name}:{key}"


def relationship_id(kind: str, from_: str, to: str) -> str:
    """A relationship's ID unless it gives one: `kind:from->to`, as every SDK derives it."""
    return f"{kind}:{from_}->{to}"


def _nonempty(value: object) -> bool:
    return isinstance(value, str) and bool(value.strip())


def _checked_data(data: object) -> None:
    if not isinstance(data, Mapping):
        raise TypeError("Item data must be a JSON object")
    canonical_json(data)


def _checked_node(node: Mapping[str, Any]) -> dict[str, Any]:
    if not isinstance(node, Mapping):
        raise TypeError("A node is a dict with an id, kind and label")
    if not _nonempty(node.get("id")) or not _nonempty(node.get("kind")) or not isinstance(node.get("label"), str):
        raise TypeError("A node needs an id, kind and label")
    if node.get("data") is not None:
        _checked_data(node["data"])
    return copy.deepcopy({field: node[field] for field in _ENTITY_FIELDS if node.get(field) is not None})


class Graph:
    """An extraction's items, kept once by ID and returned in ID order. A node is a dict with an `id` (`<namespace>:<key>`,
    stable across revisions), `kind`, `label` and optionally `data` (a JSON object of facts about the item itself),
    `evidence`, `confidence` and `previousIds`; an edge has a `kind`, `from`, `to` and optionally an `id` (else
    `kind:from->to`) and the rest."""

    def __init__(self, reserved: Iterable[str] = ()) -> None:
        """An empty graph whose `reserved` namespaces are the extractor's own."""
        #: The namespaces only the extractor's own stages add items in: `draw` rejects them.
        self.reserved: tuple[str, ...] = tuple(reserved)
        self._nodes: dict[str, dict[str, Any]] = {}
        self._edges: dict[str, dict[str, Any]] = {}

    def draw(self, node: Mapping[str, Any]) -> None:
        """Adds an entity in a namespace the extractor doesn't reserve, as a team's stage does; fails on a reserved
        one."""
        identifier = node.get("id") if isinstance(node, Mapping) else None
        if not isinstance(identifier, str) or ":" not in identifier:
            raise ValueError(f"Node {json.dumps(identifier)} needs a namespace")
        namespace, key = identifier.split(":", 1)
        Namespace(namespace, self.reserved).id(key)
        self.entity(node)

    def entity(self, node: Mapping[str, Any]) -> None:
        """Adds an entity in any namespace, reserved ones included: what the extractor's own stages use. An entity
        added again keeps the first."""
        checked = _checked_node(node)
        if checked["id"] in self._edges:
            raise ValueError(f"Entity and relationship share ID {json.dumps(checked['id'])}")
        self._nodes.setdefault(checked["id"], checked)

    def connect(self, edge: Mapping[str, Any]) -> None:
        """Adds a relationship; its ID is `kind:from->to` unless the edge gives one."""
        if not isinstance(edge, Mapping) or not all(_nonempty(edge.get(field)) for field in ("kind", "from", "to")):
            raise TypeError("An edge needs a kind and both endpoints")
        identifier = edge.get("id")
        if identifier is None:
            identifier = relationship_id(edge["kind"], edge["from"], edge["to"])
        if not _nonempty(identifier):
            raise TypeError("A relationship needs a nonempty ID")
        if edge.get("data") is not None:
            _checked_data(edge["data"])
        if identifier in self._nodes:
            raise ValueError(f"Entity and relationship share ID {json.dumps(identifier)}")
        existing = self._edges.get(identifier)
        if existing is not None:
            if any(existing[field] != edge[field] for field in ("kind", "from", "to")):
                raise ValueError(f"Relationship ID {json.dumps(identifier)} identifies different endpoints or kinds")
            return
        fields = {field: edge[field] for field in _RELATIONSHIP_FIELDS[1:] if edge.get(field) is not None}
        self._edges[identifier] = copy.deepcopy({"id": identifier, **fields})

    def entities(self) -> list[dict[str, Any]]:
        """Its entities, in ID order."""
        return [copy.deepcopy(node) for node in sorted(self._nodes.values(), key=lambda item: _sort_key(item["id"]))]

    def relationships(self) -> list[dict[str, Any]]:
        """Its relationships, in ID order."""
        return [copy.deepcopy(edge) for edge in sorted(self._edges.values(), key=lambda item: _sort_key(item["id"]))]


class Entry(Generic[Step]):
    """A starting point and the steps a reach stage follows from it: a node's fields, and its `steps`."""

    def __init__(self, node: dict[str, Any], sealed: Callable[[], bool]) -> None:
        self.node = node
        self._steps: list[Step] = []
        self._sealed = sealed

    @property
    def id(self) -> str:
        """Its ID."""
        return self.node["id"]

    @property
    def steps(self) -> list[Step]:
        """The steps it runs, in the order they were added."""
        return list(self._steps)

    def run(self, step: Step) -> None:
        """Adds a step it runs; fails once the entries are sealed."""
        if self._sealed():
            raise RuntimeError("Entry steps cannot be added after reach")
        if step not in self._steps:
            self._steps.append(step)


class Context(Generic[Analysis, Step]):
    """The state the stages of one run share: the library's analysis, the graph and the entries. It carries only the
    data being processed, never settings: a stage's options are captured by the factory that makes it."""

    def __init__(self, analysis: Analysis, reserved: Iterable[str] = ()) -> None:
        """A context for one run over `analysis`, with a graph whose `reserved` namespaces are the extractor's own."""
        #: The model the extractor read the revision into, which its stages read.
        self.analysis = analysis
        #: The items the stages add: the extraction's entities and relationships.
        self.graph = Graph(reserved)
        #: The extraction's metadata, which stages may add to.
        self.metadata: dict[str, Any] = {}
        self._entries: dict[str, Entry[Step]] = {}
        self._sealed = False

    def add_entry(self, namespace: str, key: str, label: str, data: Mapping[str, Any], steps: Iterable[Step] = ()) -> Entry[Step]:
        """Adds an entry point `namespace:key` that runs `steps`, as a team's stage does, in a namespace the extractor
        doesn't reserve. An entry added again keeps its first label and data and gains the new steps."""
        identifier = Namespace(namespace, self.graph.reserved).id(key)
        return self.entry({"id": identifier, "kind": namespace, "label": label, "data": data}, steps)

    def entry(self, node: Mapping[str, Any], steps: Iterable[Step] = ()) -> Entry[Step]:
        """Adds an entry point in any namespace, reserved ones included: what the extractor's own stages use."""
        if self._sealed:
            raise RuntimeError("Entries cannot be added after reach; put the stage before reach")
        checked = _checked_node(node)
        entry = self._entries.get(checked["id"])
        if entry is None:
            entry = Entry(checked, lambda: self._sealed)
            self._entries[checked["id"]] = entry
        for step in steps:
            entry.run(step)
        return entry

    def entries(self) -> list[Entry[Step]]:
        """The entries added so far."""
        return list(self._entries.values())

    def seal_entries(self) -> None:
        """Called by a reach stage before it consumes the entries."""
        self._sealed = True

    def finish(self) -> None:
        """Draws the entries, even when the pipeline has no reach stage."""
        self.seal_entries()
        for entry in self._entries.values():
            self.graph.entity(entry.node)


@dataclass(frozen=True)
class Guarantee(Generic[Analysis, Step]):
    """A guarantee with a check: once a stage that gives it has run, `check` says whether its promise holds of the
    context, and the run fails, naming the stage, when it doesn't. Give one where the check is cheap and meaningful; a
    stage gives a guarantee without one as its value alone."""

    #: Its value: its extractor, `/guarantee/` and its name, as `guarantee` makes it.
    name: str
    #: Whether its promise holds of the context, once a stage that gives it has run.
    check: Callable[[Context[Analysis, Step]], bool]


def _value(given: str | Guarantee[Any, Any]) -> str:
    """The value of a guarantee a stage gives, with its check or without."""
    return given.name if isinstance(given, Guarantee) else given


def _declared(stage: object, field: str) -> tuple[Any, ...]:
    """What `stage` declares it gives or needs (`field`): none for a stage that declares nothing."""
    declared = getattr(stage, field, ())
    # A lone value is a list of its characters to `tuple`, which would be a list of guarantees no stage gives.
    if isinstance(declared, (str, Guarantee)):
        raise TypeError(f"A stage's {field} is a list of guarantees")
    return tuple(declared)


@dataclass(frozen=True)
class Stage(Generic[Analysis, Step]):
    """A named stage of a pipeline: an operation over the shared context, run in the pipeline's order. It may say what
    it requires of earlier stages and what it promises later ones as guarantees (decision 0231): it `needs` one an
    earlier stage `gives`, rather than relying on the order or names of the stages."""

    #: Its name: the extractor's namespace and its own (`turbo/tasks`), as `stage_names` makes it.
    name: str
    #: What it does over the shared context; what it raises fails the run, naming the stage.
    run: Callable[[Context[Analysis, Step]], None]
    #: The guarantees it gives the stages after it: each a value, as `guarantee` makes it, or a `Guarantee`, whose check
    #: runs once it has run.
    gives: tuple[str | Guarantee[Analysis, Step], ...] = ()
    #: The values of the guarantees it needs a stage before it to give.
    needs: tuple[str, ...] = ()

    def __post_init__(self) -> None:
        """Keeps what it gives and needs as tuples; fails on a lone guarantee where a list of them belongs."""
        object.__setattr__(self, "gives", _declared(self, "gives"))
        object.__setattr__(self, "needs", _declared(self, "needs"))


def _unmet(stages: tuple[Any, ...]) -> str | None:
    """The SDK contract's words for the first stage of `stages` that needs a guarantee no stage before it gives, in the
    order they run, naming the first stage after it that gives it, if one does; `None` when each need is met."""
    given = [{_value(each) for each in _declared(stage, "gives")} for stage in stages]
    for index, stage in enumerate(stages):
        for need in _declared(stage, "needs"):
            if any(need in earlier for earlier in given[:index]):
                continue
            giver = next((later for later, gives in zip(stages[index + 1 :], given[index + 1 :]) if need in gives), None)
            if giver is None:
                return _say("guarantee_not_given", stage=stage.name, guarantee=need)
            return _say("guarantee_given_later", stage=stage.name, guarantee=need, giver=giver.name)
    return None


def _kept(replaced: Any, stage: Any) -> Any:
    """`stage`, in place of `replaced`: each guarantee it gives without a check keeps every check `replaced` declares of
    it, all of which must hold, so a wrapper that skips the stage it wraps is still found out. Fails, with the SDK
    contract's words, when it doesn't give each guarantee `replaced` gave."""
    gives = _declared(stage, "gives")
    values = {_value(each) for each in gives}
    before = _declared(replaced, "gives")
    dropped = next((_value(each) for each in before if _value(each) not in values), None)
    if dropped is not None:
        raise ValueError(_say("guarantee_dropped", stage=stage.name, replaced=replaced.name, guarantee=dropped))

    def keep(given: Any) -> Any:
        if isinstance(given, Guarantee):
            return given
        held = tuple(each.check for each in before if isinstance(each, Guarantee) and each.name == given)
        if not held:
            return given
        return Guarantee(given, lambda context: all(check(context) for check in held))

    kept = tuple(keep(each) for each in gives)
    if all(now is then for now, then in zip(kept, gives)):
        return stage
    return Stage(stage.name, stage.run, kept, _declared(stage, "needs"))


def _gave(stage: Any, context: Context[Any, Any]) -> None:
    """Runs the check of each guarantee `stage` gives that has one, once it has run over `context`; fails, with the SDK
    contract's words, when one doesn't hold."""
    for given in _declared(stage, "gives"):
        if isinstance(given, Guarantee) and not given.check(context):
            raise RuntimeError(_say("guarantee_broken", stage=stage.name, guarantee=given.name))


class StageFailedError(Exception):
    """A pipeline's stage failed: `Stage "<name>" failed`, raised from the stage's error. A failure's summary says these
    words, the SDK's own, for a stage the pipeline ran, never what its cause says."""

    def __init__(self, stage: str) -> None:
        super().__init__(f"Stage {json.dumps(stage, ensure_ascii=False)} failed")
        #: The stage that failed.
        self.stage = stage


# The errors pipelines raised for stages that failed, each with its words and those words as the SDKs' message: an
# error raised another way, whatever it says, never reaches a summary as a stage's. Held weakly, so a handled failure
# and what it holds are freed.
_raised: weakref.WeakKeyDictionary[StageFailedError, tuple[str, dict]] = weakref.WeakKeyDictionary()


def _stage_said(error: object) -> tuple[str, dict] | None:
    """The words a pipeline raised `error` with, for a stage that failed, and them as the SDKs' message; `None` for any
    other value."""
    # Its type, never its own `__class__`, which could run anything: the registry holds only `StageFailedError`s.
    if type(error) is not StageFailedError:
        return None
    return _raised.get(error)


def _stage_words(error: object) -> str | None:
    """The words a pipeline raised `error` with, for a stage that failed; `None` for any other value."""
    said = _stage_said(error)
    return None if said is None else said[0]


def _named(stages: Iterable[Any]) -> tuple[Any, ...]:
    """`stages`, as a tuple, each with a name and a `run`; fails, with the SDK contract's words, when two have one name."""
    stages = tuple(stages)
    names: set[str] = set()
    for stage in stages:
        name = getattr(stage, "name", None)
        if not isinstance(name, str) or not name:
            raise ValueError("A stage needs a name")
        if not callable(getattr(stage, "run", None)):
            raise TypeError(f"The stage `{name}` needs a run(context)")
        if name in names:
            raise ValueError(_say("stage_duplicate", name=name, stages=", ".join(each.name for each in stages)))
        names.add(name)
    return stages


class Pipeline(Generic[Analysis, Step]):
    """Immutable, ordered named stages. A composition that names a stage it doesn't have, or has two stages with one
    name, fails when it is composed; one in which a stage needs a guarantee no stage before it gives fails when it is
    checked or run, before any stage runs."""

    def __init__(self, stages: Iterable[Stage[Analysis, Step]] = ()) -> None:
        """A pipeline of `stages`, in order; fails when two have one name, before any runs."""
        #: Its stages, in the order they run.
        self.stages: tuple[Stage[Analysis, Step], ...] = _named(stages)

    def _index(self, name: str, place: str) -> int:
        for index, stage in enumerate(self.stages):
            if stage.name == name:
                return index
        stages = ", ".join(stage.name for stage in self.stages)
        raise ValueError(_say("stage_missing", place=place, name=name, stages=stages))

    def before(self, name: str, *add: Stage[Analysis, Step]) -> Pipeline[Analysis, Step]:
        """A new pipeline with `add` before the stage named `name`; fails when it has no such stage, or a name twice."""
        index = self._index(name, "before")
        return Pipeline((*self.stages[:index], *add, *self.stages[index:]))

    def after(self, name: str, *add: Stage[Analysis, Step]) -> Pipeline[Analysis, Step]:
        """A new pipeline with `add` after the stage named `name`; fails when it has no such stage, or a name twice."""
        index = self._index(name, "after") + 1
        return Pipeline((*self.stages[:index], *add, *self.stages[index:]))

    def replace(self, name: str, stage: Stage[Analysis, Step]) -> Pipeline[Analysis, Step]:
        """A new pipeline with `stage` in place of the one named `name`; fails when it has no such stage, then when it
        has a name twice, then when `stage` doesn't give each guarantee the one it replaces gave. A guarantee `stage`
        gives without a check keeps every check the replaced stage declares of it, each of which must hold."""
        index = self._index(name, "in place of")
        before, after = self.stages[:index], self.stages[index + 1 :]
        # A name twice fails before a guarantee the replacement drops: a composition's names are checked first.
        _named((*before, stage, *after))
        return Pipeline((*before, _kept(self.stages[index], stage), *after))

    def without(self, name: str) -> Pipeline[Analysis, Step]:
        """A new pipeline without the stage named `name`; fails when it has no such stage."""
        index = self._index(name, "without")
        return Pipeline((*self.stages[:index], *self.stages[index + 1 :]))

    def check(self) -> None:
        """Fails, with the SDK contract's words, when a stage needs a guarantee no stage before it gives: the first such
        need, in the order the stages run, naming the stage after it that gives it, if one does (decision 0231). An
        extraction checks it before it reads anything, so no other failure comes first."""
        failure = _unmet(self.stages)
        if failure is not None:
            raise ValueError(failure)

    def run(self, context: Context[Analysis, Step]) -> None:
        """Checks the pipeline's guarantees (`check`), then runs each stage over `context`, in order, then draws the
        context's entries. A stage's failure raises `StageFailedError` (`Stage "<name>" failed`) from the stage's error;
        a guarantee it gives whose check then finds it doesn't hold raises, with the SDK contract's words."""
        self.check()
        for stage in self.stages:
            try:
                stage.run(context)
            except Exception as error:
                failure = StageFailedError(stage.name)
                # The name as written, quoted as the words quote it.
                _raised[failure] = (str(failure), _message(STAGE_FAILED, stage=json.dumps(stage.name, ensure_ascii=False)))
                raise failure from error
            _gave(stage, context)
        context.finish()
