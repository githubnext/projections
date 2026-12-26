"""Stages: the steps that turn a revision's migrations into the extraction. `defaults` is the `django-migrations`
built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a named
one, or one replaced."""

from __future__ import annotations

from typing import Optional

from projections import Pipeline, Stage

from ._fields import Backend
from .constants import STAGE_ENTITIES, STAGE_FILES, STAGE_MIGRATIONS, STAGE_STATE
from .options import Options, Swappable
from .state import Operations

__all__ = ["defaults", "entities", "files", "migrations_stage", "state_stage"]


def files(apps: Optional[list[str]] = None, exclude: Optional[list[str]] = None) -> Stage:
    """The files stage (`STAGE_FILES`): the apps the globs `apps` select but those `exclude` leaves out (`Options.apps`,
    `Options.exclude`), each with its migration modules."""
    return Stage(STAGE_FILES, lambda database: database.read_files(apps, exclude))


def migrations_stage(swappable: Optional[Swappable] = None) -> Stage:
    """The migrations stage (`STAGE_MIGRATIONS`): the migrations parsed and ordered, a swappable setting's model by
    `swappable` (`Options.swappable`)."""
    swappable = Swappable() if swappable is None else swappable
    return Stage(STAGE_MIGRATIONS, lambda database: database.read_migrations(swappable))


def state_stage(swappable: Optional[Swappable] = None, operations: Optional[Operations] = None) -> Stage:
    """The state stage (`STAGE_STATE`): the migrations' operations replayed with `operations` (Django's,
    `Operations.django()`, or a team's), a swappable setting's model by `swappable` (`Options.swappable`)."""
    swappable = Swappable() if swappable is None else swappable
    operations = Operations.django() if operations is None else operations
    return Stage(STAGE_STATE, lambda database: database.replay(swappable, operations))


def entities(
    backend: Backend = Backend.POSTGRESQL,
    swappable: Optional[Swappable] = None,
    fields: Optional[dict[str, str]] = None,
) -> Stage:
    """The entities stage (`STAGE_ENTITIES`): the tables drawn with `backend`'s column types, a swappable setting's model
    by `swappable`, and the Django field class each custom field class in `fields` stands for (`Options.backend`,
    `Options.swappable`, `Options.fields`)."""
    swappable = Swappable() if swappable is None else swappable
    fields = {} if fields is None else fields
    return Stage(STAGE_ENTITIES, lambda database: database.draw(backend, swappable, fields))


def defaults(options: Optional[Options] = None) -> Pipeline:
    """The `django-migrations` built-in: its stages, in order, each given its part of `Options`, the state stage Django's
    operations."""
    options = Options() if options is None else options
    return Pipeline(
        [
            files(options.apps, options.exclude),
            migrations_stage(options.swappable),
            state_stage(options.swappable, Operations.django()),
            entities(options.backend, options.swappable, options.fields),
        ]
    )
