"""The facts of the initialized Django model registry: each model's table, columns, keys, indexes, constraints and
relations as Django resolves them, and the convention facts a team's conventions are made of (its classes, mixins,
class attributes, declared Meta options, managers, and each field's class and deconstructed options). The Rust library
(`packages/extractors/django-models`) draws the database/v0 graph from them, so a team composes its own conventions on
top without running Django again."""
import math

from projections_django_values import Unserializable, qualified, serialize, symbol


class Facts:
    def __init__(self):
        self.limitations = []

    def value(self, where, value, convert=serialize):
        """A value's stable serialization, or null and a limitation naming where it is when it has none."""
        try:
            return convert(value)
        except Unserializable as error:
            reason = str(error)
        except Exception as error:
            # Project code such as deconstruct() raised it; its message may include a memory address.
            reason = "serializing it raised " + qualified(type(error))
        self.limitations.append(where + " was recorded as null: " + reason)
        return None


def quiet(value):
    """A convention fact's stable serialization, or null when it has none. Unlike the values the built-in draws, a
    convention fact without one adds no limitation: the built-in's extraction is the same whatever it records."""
    try:
        return serialize(value)
    except Exception:
        return None


def ancestors(cls):
    """A class's bases in method resolution order, by qualified name, without itself and `object`."""
    return [qualified(base) for base in cls.__mro__[1:] if base is not object]


def plain(value):
    """Whether a class attribute is a plain value a convention can be declared with: a constant, or a list, tuple, set
    or string-keyed dictionary of them. Fields, managers, methods, classes and descriptors are not."""
    if value is None or isinstance(value, (str, bool, int)):
        return True
    if isinstance(value, float):
        return math.isfinite(value)
    if isinstance(value, (list, tuple, set, frozenset)):
        return all(plain(item) for item in value)
    if isinstance(value, dict):
        return all(isinstance(key, str) and plain(item) for key, item in value.items())
    return False


def attributes(model):
    """The plain public class attributes of a model and its bases, the nearest declaration of each name winning."""
    found = {}
    for cls in model.__mro__:
        for name, value in vars(cls).items():
            if name.startswith("_") or name in found or not plain(value):
                continue
            found[name] = quiet(value)
    return found


def columns(model, names):
    return [model._meta.get_field(name.lstrip("-")).column for name in names]


def model_facts(facts, model, connection):
    """A model's table, its columns and the keys, indexes and constraints declared on it."""
    from django.db.models import NOT_PROVIDED
    opts = model._meta
    result = {
        "label": opts.label, "app": opts.app_label, "name": opts.object_name, "table": opts.db_table,
        "class": qualified(model), "bases": ancestors(model), "attributes": attributes(model),
        "declared": {name: quiet(value) for name, value in sorted(opts.original_attrs.items())},
        "managers": {manager.name: qualified(type(manager)) for manager in opts.managers},
        "managed": opts.managed, "autoCreated": bool(opts.auto_created),
        "tablespace": opts.db_tablespace or None,
        "comment": getattr(opts, "db_table_comment", "") or None,
        "fields": [],
    }
    for field in opts.local_fields:
        if not field.column:
            continue
        try:
            data = column(facts, opts.label + "." + field.name, field, connection, NOT_PROVIDED)
        except Exception as error:
            raise RuntimeError(opts.label + "." + field.name + ": " + str(error)) from error
        result["fields"].append({
            "name": field.name, "column": field.column, "class": qualified(type(field)),
            "bases": ancestors(type(field)), "deconstructed": deconstructed(field),
            "primaryKey": field.primary_key, "unique": field.unique, "dbIndex": field.db_index,
            "data": data,
        })
    try:
        result.update(declared_keys(facts, model))
    except Exception as error:
        raise RuntimeError(opts.label + ": " + str(error)) from error
    return result


def deconstructed(field):
    """How a field deconstructs, as migrations write it: its import path and the arguments it was declared with, each
    null when it has no stable form."""
    try:
        _, path, args, kwargs = field.deconstruct()
    except Exception:
        return None
    return {"path": path, "args": [quiet(arg) for arg in args],
            "kwargs": {name: quiet(value) for name, value in sorted(kwargs.items())}}


def column(facts, where, field, connection, NOT_PROVIDED):
    """A column's data, its defaults serialized, never evaluated."""
    params = field.db_parameters(connection)
    db_default = getattr(field, "db_default", NOT_PROVIDED)
    data = {
        "type": field.get_internal_type(),
        "databaseType": params.get("type"), "nullable": field.null,
        "primaryKey": field.primary_key, "unique": field.unique,
        "maxLength": field.max_length, "autoCreated": field.auto_created,
        "hasDefault": field.has_default(),
        "default": field.default if field.has_default() else None,
        "dbDefault": db_default if db_default is not NOT_PROVIDED else None,
        "precision": getattr(field, "max_digits", None),
        "scale": getattr(field, "decimal_places", None),
        "autoNow": getattr(field, "auto_now", False),
        "autoNowAdd": getattr(field, "auto_now_add", False),
        "comment": getattr(field, "db_comment", None),
        "collation": params.get("collation"), "check": params.get("check"),
        "tablespace": field.db_tablespace or None,
        "generated": field.expression if getattr(field, "generated", False) else None,
        "persisted": getattr(field, "db_persist", None),
    }
    return {key: facts.value(where + " " + key, value) for key, value in sorted(data.items())}


def declared_keys(facts, model):
    """A model's composite primary key, unique_together, index_together, indexes and constraints."""
    opts = model._meta
    keys = {"primaryKey": None, "uniqueTogether": [], "indexTogether": [], "indexes": [], "constraints": []}
    # Django 5.2 CompositePrimaryKey has no physical column of its own.
    if getattr(opts.pk, "field_names", None):
        keys["primaryKey"] = columns(model, opts.pk.field_names)
    for group in opts.unique_together:
        keys["uniqueTogether"].append(columns(model, group))
    for group in getattr(opts, "index_together", ()):
        keys["indexTogether"].append(columns(model, group))
    for index in opts.indexes:
        _, args, kwargs = index.deconstruct()
        kwargs.pop("name", None)
        kwargs.pop("fields", None)
        keys["indexes"].append({
            "name": index.name, "columns": columns(model, index.fields),
            "definition": facts.value(opts.label + "." + index.name + " definition", (index, args, kwargs), definition),
            "orders": ["desc" if name.startswith("-") else "asc" for name in index.fields],
        })
    for item in opts.constraints:
        _, args, kwargs = item.deconstruct()
        kwargs.pop("name", None)
        kwargs.pop("fields", None)
        fields = columns(model, getattr(item, "fields", ()))
        kind = "unique" if item.__class__.__name__ == "UniqueConstraint" else "check" if item.__class__.__name__ == "CheckConstraint" else "constraint"
        keys["constraints"].append({
            "name": item.name, "type": kind, "columns": fields,
            "definition": facts.value(opts.label + "." + item.name + " definition", (item, args, kwargs), definition),
        })
    return keys


def definition(deconstructed):
    item, args, kwargs = deconstructed
    return serialize({"class": symbol(type(item)), "args": args, "options": kwargs})


def relations(facts, model, models, registry):
    """The foreign keys and ORM-only relations of a model to other tables, each with the model and table it targets
    and whether that model is among `models` (a model of another app isn't, when inputs.apps keeps some)."""
    found = []
    for field in model._meta.local_fields:
        if not field.is_relation or not field.many_to_one and not field.one_to_one:
            continue
        pairs = field.related_fields
        target = pairs[0][1].model if pairs else field.remote_field.model
        if target not in registry:
            raise ValueError("Relation target missing from Django registry: " + str(target))
        found.append({
            "field": field.name,
            "columns": [local.column for local, _ in pairs],
            "references": [remote.column for _, remote in pairs],
            "pairs": [{"table": local.model._meta.db_table, "column": local.column,
                       "targetTable": remote.model._meta.db_table, "targetColumn": remote.column}
                      for local, remote in pairs],
            "target": {"model": target._meta.label, "table": target._meta.db_table, "selected": target in models},
            "databaseConstraint": getattr(field, "db_constraint", False),
            "onDelete": facts.value(model._meta.label + "." + field.name + " onDelete", field.remote_field.on_delete),
        })
    return found
