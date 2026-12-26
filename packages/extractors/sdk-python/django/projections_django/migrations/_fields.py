"""Django's field classes: which a migration names, the internal type each has, and the column type Django's schema
editor gives it on each backend."""

from __future__ import annotations

import enum
from typing import Callable, Optional

from ._swappable import path
from .python import Call, Number

__all__ = ["Backend"]


class Backend(enum.Enum):
    """The backends whose column types Projections knows."""

    POSTGRESQL = "postgresql"
    MYSQL = "mysql"
    SQLITE = "sqlite"

    @classmethod
    def parse(cls, name: str) -> Backend:
        """The backend `name` names (`postgresql` or `postgres`, `mysql`, `sqlite` or `sqlite3`); `ValueError` for
        another."""
        known = {
            "postgresql": cls.POSTGRESQL,
            "postgres": cls.POSTGRESQL,
            "mysql": cls.MYSQL,
            "sqlite": cls.SQLITE,
            "sqlite3": cls.SQLITE,
        }
        if name not in known:
            raise ValueError(f"inputs.backend must be postgresql, mysql or sqlite, not {name}")
        return known[name]


# Django's model field classes, from `django.db.models`.
_MODELS = (
    "AutoField",
    "BigAutoField",
    "SmallAutoField",
    "BigIntegerField",
    "BinaryField",
    "BooleanField",
    "CharField",
    "CommaSeparatedIntegerField",
    "DateField",
    "DateTimeField",
    "DecimalField",
    "DurationField",
    "EmailField",
    "FileField",
    "FilePathField",
    "FloatField",
    "GeneratedField",
    "GenericIPAddressField",
    "IPAddressField",
    "ImageField",
    "IntegerField",
    "JSONField",
    "NullBooleanField",
    "PositiveBigIntegerField",
    "PositiveIntegerField",
    "PositiveSmallIntegerField",
    "SlugField",
    "SmallIntegerField",
    "TextField",
    "TimeField",
    "URLField",
    "UUIDField",
    "ForeignKey",
    "OneToOneField",
    "ManyToManyField",
)

# `django.contrib.postgres`'s field classes.
_POSTGRES = (
    "ArrayField",
    "HStoreField",
    "CICharField",
    "CIEmailField",
    "CITextField",
    "IntegerRangeField",
    "BigIntegerRangeField",
    "DecimalRangeField",
    "DateTimeRangeField",
    "DateRangeField",
    "JSONField",
    "SearchVectorField",
)

# `django.contrib.gis`'s field classes.
_GIS = (
    "GeometryField",
    "PointField",
    "LineStringField",
    "PolygonField",
    "MultiPointField",
    "MultiLineStringField",
    "MultiPolygonField",
    "GeometryCollectionField",
    "RasterField",
)

# A composite primary key, which has no column of its own.
_COMPOSITE = "CompositePrimaryKey"

# The internal type Django reports for each field class that reports another's.
_INTERNAL = {
    "EmailField": "CharField",
    "URLField": "CharField",
    "CommaSeparatedIntegerField": "CharField",
    "ImageField": "FileField",
    "CIEmailField": "CICharField",
}

# The `max_length` each field class has when its call gives none.
_MAX_LENGTHS = {
    "EmailField": 254,
    "CIEmailField": 254,
    "URLField": 200,
    "SlugField": 50,
    "FileField": 100,
    "ImageField": 100,
    "FilePathField": 100,
    "GenericIPAddressField": 39,
    "UUIDField": 32,
}

# The plain type a key column referencing a field of each class takes, on every backend or only those named.
_RELATED = {"AutoField": "IntegerField", "BigAutoField": "BigIntegerField", "SmallAutoField": "SmallIntegerField"}
# Only MySQL's keys match an unsigned type.
_RELATED_SIGNED = {
    "PositiveIntegerField": "IntegerField",
    "PositiveBigIntegerField": "BigIntegerField",
    "PositiveSmallIntegerField": "SmallIntegerField",
}


def django_class(named: str) -> Optional[str]:
    """The Django field class `named` names (`django.db.models.CharField`, `django.contrib.postgres.fields.ArrayField`):
    its class name, or `None` for a class Django doesn't define."""
    module, name = named.rsplit(".", 1) if "." in named else ("", named)
    if module == "django.db.models" or module.startswith("django.db.models.fields"):
        if name in _MODELS or name == _COMPOSITE:
            return name
        return None
    if module.startswith("django.contrib.postgres.fields") or module == "django.contrib.postgres.search":
        return name if name in _POSTGRES else None
    if module.startswith("django.contrib.gis.db.models"):
        return name if name in _GIS or name in _MODELS else None
    return None


def known(named: str) -> Optional[str]:
    """Whether `named` is a field class Projections reads, given as a class name or path: its class name."""
    found = django_class(named)
    if found is not None:
        return found
    return named if named in (*_MODELS, *_POSTGRES, *_GIS, _COMPOSITE) else None


def is_foreign_key(name: str) -> bool:
    """Whether a field class makes a foreign-key column."""
    return name in ("ForeignKey", "OneToOneField")


def internal_type(name: str) -> str:
    """The internal type Django reports for a field class (`Field.get_internal_type()`)."""
    return _INTERNAL.get(name, name)


def default_max_length(name: str) -> Optional[int]:
    """The `max_length` a field class has when its call gives none."""
    return _MAX_LENGTHS.get(name)


def _number(call: Call, name: str) -> Optional[str]:
    value = call.kwarg(name)
    return value.text if isinstance(value, Number) else None


def database_type(name: str, call: Call, backend: Backend) -> Optional[str]:
    """The column type the field class `name`, called as `call`, has on `backend`, as Django's schema editor writes it;
    `None` when it depends on more than the migration says."""
    written = _number(call, "max_length")
    default = default_max_length(name)
    max_length = written if written is not None else (None if default is None else str(default))
    internal = internal_type(name)
    for names, backends, column in _COLUMNS:
        if internal in names and backend in backends:
            return column(call, backend, max_length)
    if internal == "ArrayField" and backend == Backend.POSTGRESQL:
        return _array(call, backend)
    if internal == "RasterField" and backend == Backend.POSTGRESQL:
        return "raster"
    if internal in _GIS and backend in (Backend.POSTGRESQL, Backend.MYSQL):
        return _geometry(internal, call, backend)
    return None


def _fixed(column: str) -> Callable[[Call, Backend, Optional[str]], str]:
    return lambda call, backend, max_length: column


def _varchar(call: Call, backend: Backend, max_length: Optional[str]) -> str:
    return "varchar" if max_length is None else f"varchar({max_length})"


def _decimal(call: Call, backend: Backend, max_length: Optional[str]) -> str:
    digits, places = _number(call, "max_digits"), _number(call, "decimal_places")
    return "numeric" if digits is None or places is None else f"numeric({digits}, {places})"


def _array(call: Call, backend: Backend) -> Optional[str]:
    base_field = call.arg(0, "base_field")
    if not isinstance(base_field, Call):
        return None
    named = path(base_field.function)
    name = None if named is None else known(named)
    base = None if name is None else database_type(name, base_field, backend)
    if base is None:
        return None
    size = _number(call, "size")
    return f"{base}[]" if size is None else f"{base}[{size}]"


def _geometry(name: str, call: Call, backend: Backend) -> str:
    geometry = name[: -len("Field")].upper() if name.endswith("Field") else name.upper()
    if backend == Backend.MYSQL:
        return geometry
    srid = _number(call, "srid") or "4326"
    geography = call.kwarg("geography")
    kind = "geography" if geography is not None and geography.as_bool() is True else "geometry"
    return f"{kind}({geometry},{srid})"


_ALL = (Backend.POSTGRESQL, Backend.MYSQL, Backend.SQLITE)
_PG = (Backend.POSTGRESQL,)
_MY = (Backend.MYSQL,)
_LITE = (Backend.SQLITE,)

# Each internal type's column on the backends named, in the order Django's schema editors are read.
_COLUMNS = (
    (("AutoField", "IntegerField"), (Backend.POSTGRESQL, Backend.SQLITE), _fixed("integer")),
    (("AutoField",), _MY, _fixed("integer AUTO_INCREMENT")),
    (("BigAutoField",), _PG, _fixed("bigint")),
    (("BigIntegerField",), _ALL, _fixed("bigint")),
    (("BigAutoField",), _MY, _fixed("bigint AUTO_INCREMENT")),
    (("BigAutoField", "SmallAutoField"), _LITE, _fixed("integer")),
    (("SmallAutoField",), _PG, _fixed("smallint")),
    (("SmallIntegerField",), _ALL, _fixed("smallint")),
    (("SmallAutoField",), _MY, _fixed("smallint AUTO_INCREMENT")),
    (("IntegerField",), _MY, _fixed("integer")),
    (("BinaryField",), _PG, _fixed("bytea")),
    (("BinaryField",), _MY, _fixed("longblob")),
    (("BinaryField",), _LITE, _fixed("BLOB")),
    (("BooleanField", "NullBooleanField"), _PG, _fixed("boolean")),
    (("BooleanField", "NullBooleanField"), _ALL, _fixed("bool")),
    (("CharField", "SlugField", "FileField", "FilePathField"), _ALL, _varchar),
    (("DateField",), _ALL, _fixed("date")),
    (("DateTimeField",), _PG, _fixed("timestamp with time zone")),
    (("DateTimeField",), _MY, _fixed("datetime(6)")),
    (("DateTimeField",), _LITE, _fixed("datetime")),
    (("DecimalField",), (Backend.POSTGRESQL, Backend.MYSQL), _decimal),
    (("DecimalField",), _LITE, _fixed("decimal")),
    (("DurationField",), _PG, _fixed("interval")),
    (("DurationField",), _ALL, _fixed("bigint")),
    (("FloatField",), (Backend.POSTGRESQL, Backend.MYSQL), _fixed("double precision")),
    (("FloatField",), _LITE, _fixed("real")),
    (("IPAddressField", "GenericIPAddressField"), _PG, _fixed("inet")),
    (("IPAddressField",), _ALL, _fixed("char(15)")),
    (("GenericIPAddressField",), _ALL, _fixed("char(39)")),
    (("JSONField",), _PG, _fixed("jsonb")),
    (("JSONField",), _MY, _fixed("json")),
    (("JSONField",), _LITE, _fixed("text")),
    (("PositiveBigIntegerField",), _PG, _fixed("bigint")),
    (("PositiveBigIntegerField",), _MY, _fixed("bigint UNSIGNED")),
    (("PositiveBigIntegerField",), _LITE, _fixed("bigint unsigned")),
    (("PositiveIntegerField",), _PG, _fixed("integer")),
    (("PositiveIntegerField",), _MY, _fixed("integer UNSIGNED")),
    (("PositiveIntegerField",), _LITE, _fixed("integer unsigned")),
    (("PositiveSmallIntegerField",), _PG, _fixed("smallint")),
    (("PositiveSmallIntegerField",), _MY, _fixed("smallint UNSIGNED")),
    (("PositiveSmallIntegerField",), _LITE, _fixed("smallint unsigned")),
    (("TextField",), _MY, _fixed("longtext")),
    (("TextField",), _ALL, _fixed("text")),
    (("TimeField",), _MY, _fixed("time(6)")),
    (("TimeField",), _ALL, _fixed("time")),
    (("UUIDField",), _PG, _fixed("uuid")),
    (("UUIDField",), _ALL, _fixed("char(32)")),
    (("HStoreField",), _PG, _fixed("hstore")),
    (("CICharField", "CITextField"), _PG, _fixed("citext")),
    (("IntegerRangeField",), _PG, _fixed("int4range")),
    (("BigIntegerRangeField",), _PG, _fixed("int8range")),
    (("DecimalRangeField",), _PG, _fixed("numrange")),
    (("DateTimeRangeField",), _PG, _fixed("tstzrange")),
    (("DateRangeField",), _PG, _fixed("daterange")),
    (("SearchVectorField",), _PG, _fixed("tsvector")),
)


def related_type(name: str, call: Call, backend: Backend) -> Optional[str]:
    """The type a key column referencing a field of the class `name` has (`Field.rel_db_type`): an automatic key's plain
    integer type, otherwise the field's own."""
    if name in _RELATED:
        plain = _RELATED[name]
    elif name in _RELATED_SIGNED and backend != Backend.MYSQL:
        plain = _RELATED_SIGNED[name]
    else:
        plain = name
    return database_type(plain, call, backend)
