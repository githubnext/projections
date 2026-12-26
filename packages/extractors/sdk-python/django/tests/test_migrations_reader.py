"""`projections_django.migrations`' reader: the Python a migration is written in, its lists, its names resolved, its
dependencies ordered, its apps found and labelled, and Django's column types. These are the Rust built-in's own unit
tests, ported with it, so the reader reads as it did. Run them with the SDK and the library on `PYTHONPATH`, as
`cargo test -p projections-extractor-django-migrations --test library` does."""

import time
import unittest

from projections_django.migrations import DEFAULT_EXCLUDE, Dependency, Globs, discover, label, loader
from projections_django.migrations._drawing import value as draw_value
from projections_django.migrations._fields import Backend, database_type, django_class, known, related_type
from projections_django.migrations._lists import Unreadable, read
from projections_django.migrations.constants import HELPER_BUDGET, HELPER_DEPTH
from projections_django.migrations.loader import App, Migration, order, resolve
from projections_django.migrations.python import (
    Attribute,
    Bool,
    Call,
    Compare,
    Comparison,
    Comprehension,
    Dict,
    For,
    If,
    List,
    Name,
    NameTarget,
    Number,
    Opaque,
    OpaqueCondition,
    ReadError,
    Set,
    Starred,
    Str,
    Sum,
    Tuple,
    Unpack,
    parse,
    render,
)


def value(source):
    """The value a class body's `x = <source>` gives `x`."""
    module = parse(f"class M:\n    x = {source}\n", "m.py", "app.migrations")
    return module.classes[0].get("x")


def operations(source):
    """The operations the `Migration` class of `source` lists, rendered; `Unreadable` saying why they can't be read."""
    module = parse(source, "m.py", "app.migrations")
    cls = next(cls for cls in module.classes if cls.name == "Migration")
    return [render(item) for item in read(cls.get("operations"), module, cls.line)]


def unreadable(source):
    """Why the operations of `source` can't be read."""
    try:
        operations(source)
    except Unreadable as reason:
        return str(reason)
    raise AssertionError("The operations were read")


class ReadsPython(unittest.TestCase):
    def test_reads_literals_calls_and_containers(self):
        self.assertEqual(value("'a' \"b\""), Str("ab"))
        self.assertEqual(value("'''x\ny'''"), Str("x\ny"))
        self.assertEqual(value(r"'\u00e9\n\x41'"), Str("é\nA"))
        self.assertEqual(value(r"r'\d+'"), Str(r"\d+"))
        self.assertEqual(value("-12"), Number("-12"))
        self.assertEqual(value("1e-3"), Number("1e-3"))
        self.assertEqual(value("(1,)"), Tuple([Number("1")]))
        self.assertEqual(value("(1)"), Number("1"))
        self.assertEqual(value("{}"), Dict([]))
        self.assertEqual(value("{'a'}"), Set([Str("a")]))
        self.assertEqual(value("{'a': 1,}"), Dict([(Str("a"), Number("1"))]))
        call = value("models.CharField(max_length=20, null=True,)")
        self.assertEqual(call.kwarg("max_length"), Number("20"))
        self.assertEqual(call.kwarg("null"), Bool(True))
        self.assertEqual(call.function, Attribute(Name("models"), "CharField"))

    def test_keeps_operators_lambdas_and_f_strings_as_written(self):
        for written in [
            "models.Q(a=1) | models.Q(b=2)",
            "a + b * c",
            "lambda: 1",
            "lambda x, y: x",
            "{x for x in y}",
            "(x for x in y)",
            "f'{a}'",
            "f(*args)",
            "a.b[0]",
            "not x",
        ]:
            self.assertEqual(value(written), Opaque(written), written)
        self.assertEqual(value("[1 - 2, 3]"), List([Opaque("1 - 2"), Number("3")]))

    def test_reads_sums_starred_items_and_list_comprehensions(self):
        self.assertEqual(value("(A\n + B + C)"), Sum([Name("A"), Name("B"), Name("C")], "A + B + C"))
        self.assertEqual(value("[*A, b]"), List([Starred(Name("A")), Name("b")]))
        self.assertIsNone(value("[*A, b]").items())
        written = "[f(m) for m, n in PAIRS if m not in ('a',) if n == 1 if m.x]"
        comprehension = value(written)
        self.assertIsInstance(comprehension, Comprehension)
        self.assertEqual(comprehension.text, written)
        self.assertEqual(
            comprehension.clauses,
            [
                For(Unpack(["m", "n"]), Name("PAIRS")),
                If(Compare(Name("m"), Comparison.NOT_IN, Tuple([Str("a")]))),
                If(Compare(Name("n"), Comparison.EQUAL, Number("1"))),
                If(OpaqueCondition("m.x")),
            ],
        )
        self.assertEqual(value("[m for (m) in A]").clauses[0], For(NameTarget("m"), Name("A")))
        self.assertEqual(value("[m for (m,) in A]").clauses[0], For(Unpack(["m"]), Name("A")))
        self.assertEqual(value("[m for m, in A]").clauses[0], For(Unpack(["m"]), Name("A")))
        self.assertEqual(value("[m for [m] in A]"), Opaque("[m for [m] in A]"))
        # Module-level assignments are read; one that can't be is passed over.
        module = parse("A = [1]\nB: int = 2\nC = 1,, 2\n\nclass M:\n    x = A\n", "m.py", "app.migrations")
        self.assertEqual(module.value("A", 6), (List([Number("1")]), 1))
        self.assertIsNone(module.value("A", 1))
        self.assertEqual((module.value("B", 6), module.value("C", 6)), (None, None))

    def test_reads_imports_and_class_bodies_but_not_methods(self):
        source = """\
import django.db.models.deletion
from django.db import migrations, models as m
from django.conf import settings
from . import fields
from ..utils import (helper as h, other)

def forwards(apps, schema_editor):
    x = 1

class Migration(migrations.Migration):
    '''Docs.'''
    initial = True
    dependencies = [
        # A comment.
        ('shop', '0001_initial'),
    ]

    def method(self):
        operations = []

    operations = []
"""
        module = parse(source, "shop/migrations/0002.py", "shop.migrations")
        self.assertEqual(
            sorted(module.imports.items()),
            [
                ("django", "django"),
                ("fields", "shop.migrations.fields"),
                ("h", "shop.utils.helper"),
                ("m", "django.db.models"),
                ("migrations", "django.db.migrations"),
                ("other", "shop.utils.other"),
                ("settings", "django.conf.settings"),
            ],
        )
        cls = module.classes[0]
        self.assertEqual((cls.name, cls.line), ("Migration", 10))
        self.assertEqual(cls.get("initial"), Bool(True))
        self.assertEqual(cls.get("operations"), List([]))
        self.assertEqual(len(cls.get("dependencies").items()), 1)
        self.assertEqual(module.dotted(Attribute(Name("m"), "F")), "django.db.models.F")

    def test_fails_on_unterminated_strings_and_brackets_with_the_line(self):
        with self.assertRaises(ReadError) as raised:
            parse("x = 1\ny = 'abc\n", "a.py", "")
        self.assertEqual(str(raised.exception), "a.py:2: unterminated string")
        with self.assertRaises(ReadError) as raised:
            parse("class M:\n    x = [1,\n", "a.py", "")
        self.assertTrue(str(raised.exception).startswith("a.py:"), raised.exception)

    def test_reads_what_only_a_parameterless_single_return_function_returns(self):
        source = '''\
def key() -> models.UUIDField:
    """The key."""
    return models.UUIDField(primary_key=True)

def inline(): return models.TextField()

def takes(size):
    return models.CharField(max_length=size)

@cache
def decorated():
    return models.TextField()

def computed():
    field = models.TextField()
    return field

def rebound():
    return models.TextField()

rebound = other

def redefined():
    return models.UUIDField()

if FLAG:
    def redefined():
        return models.BigAutoField()

def imported():
    return models.UUIDField()

try:
    from app.fields import imported
except ImportError:
    pass

def chosen():
    return models.UUIDField() if FLAG else models.TextField()

def named():
    return FIELD

class M:
    x = 1
'''
        module = parse(source, "m.py", "app.migrations")
        helpers = module.helpers()

        def called(name):
            function = helpers.get(name)
            return None if function is None else render(function.returns.function)

        self.assertEqual(called("key"), "models.UUIDField")
        self.assertEqual(called("inline"), "models.TextField")
        for unread in ["takes", "decorated", "computed", "rebound", "redefined", "imported", "chosen", "named"]:
            self.assertIsNone(called(unread), unread)
        self.assertEqual(module.classes[0].get("x"), Number("1"))

    def test_reads_long_numbers_in_linear_time_and_never_converts_one_too_long_to_fit(self):
        digits = "9" * 200_000
        started = time.monotonic()
        self.assertEqual(value(digits), Number(digits))
        self.assertEqual(value(f"0x{digits}"), Number(f"0x{digits}"))
        self.assertLess(time.monotonic() - started, 5)
        self.assertIsNone(Number(digits).as_int())
        self.assertEqual(Number("-9223372036854775808").as_int(), -(1 << 63))
        self.assertIsNone(Number("9223372036854775808").as_int())
        self.assertEqual(Number("000042").as_int(), 42)
        # As data, a number too long to fit is its text.
        self.assertEqual(draw_value(Number(digits)), {"expression": digits})
        self.assertEqual(
            unreadable(f"class Migration:\n    operations = [op(m) for m in (1,) if m == {digits}]\n"),
            f"{digits} isn't a literal",
        )

    def test_renders_strings_as_the_rust_built_in_did(self):
        self.assertEqual(render(Str('a"b\\c\n\u00e9\u0301\x7f')), '"a\\"b\\\\c\\n\u00e9\\u{301}\\u{7f}"')
        self.assertEqual(render(Tuple([Str("a")])), '("a",)')


class ReadsLists(unittest.TestCase):
    def test_reads_concatenated_module_level_lists(self):
        source = (
            "A = [op('a')]\nB = (op('b'),)\nC = [op('c')]\n\n"
            "class Migration:\n    operations = (\n        A\n        + B\n        + C\n    )\n"
        )
        self.assertEqual(operations(source), ['op("a")', 'op("b")', 'op("c")'])

    def test_reads_starred_lists_and_comprehensions_over_literals(self):
        source = (
            "MODELS = ('region', 'site', 'rack')\nFIELDS = ('lft', 'rght')\n\nclass Migration:\n    operations = [\n"
            "        first(),\n        *[add(model_name=m, name='path') for m in MODELS if m != 'site'],\n"
            "        *[remove(m, f) for m in MODELS for f in FIELDS if m in ('rack',)],\n"
            "        *[pair(a, b) for a, b in [('x', 1), ('y', 2)]],\n        *MODELS[:0],\n    ]\n"
        )
        # A subscript is never evaluated.
        self.assertEqual(unreadable(source), "MODELS[:0] isn't a list")
        self.assertEqual(
            operations(source.replace("        *MODELS[:0],\n", "")),
            [
                "first()",
                'add(model_name="region", name="path")',
                'add(model_name="rack", name="path")',
                'remove("rack", "lft")',
                'remove("rack", "rght")',
                'pair("x", 1)',
                'pair("y", 2)',
            ],
        )

    def test_says_why_a_list_can_t_be_read(self):
        def one(written):
            return unreadable(f"class Migration:\n    operations = {written}\n")

        self.assertEqual(one("build()"), "build() isn't a list")
        self.assertEqual(one("OPS"), "OPS isn't a list the module assigns before using it")
        self.assertEqual(
            one("[op(m) for m in ('a',) if m.startswith('a')]"),
            "the condition m.startswith('a') isn't a comparison with a literal",
        )
        self.assertEqual(one("[op(m) for m in models()]"), "models() isn't a list")
        # A name assigned after the class isn't one the class can use.
        self.assertEqual(
            unreadable("class Migration:\n    operations = OPS\n\nOPS = []\n"),
            "OPS isn't a list the module assigns before using it",
        )

    def test_compares_literals_as_python_does_and_unpacks_as_the_target_is_written(self):
        def source(written):
            return f"SKIP = 'site'\n\nclass Migration:\n    operations = {written}\n"

        self.assertEqual(operations(source("[op(m) for m in (1, 2) if m == True]")), ["op(1)"])
        self.assertEqual(unreadable(source("[op(m) for m in (0x10, 1.5) if m in (16.0, 3/2)]")), "3/2 isn't a literal")
        self.assertEqual(operations(source("[op(m) for m in (0x10, 1.5) if m in (16.0, 1.5)]")), ["op(0x10)", "op(1.5)"])
        self.assertEqual(operations(source("[op(m) for m in (9007199254740993,) if m == 9007199254740992]")), [])
        self.assertEqual(
            unreadable(source("[op(m) for m in (9007199254740993,) if m == 9007199254740992.0]")),
            "9007199254740993 and 9007199254740992.0 can't be compared exactly",
        )
        # A member must be a literal: a name isn't resolved where the list is built.
        self.assertEqual(unreadable(source("[op(m) for m in ('site',) if m not in (SKIP,)]")), "SKIP isn't a literal")
        self.assertEqual(operations(source("[op(m) for m in ('site', 'rack') if m != SKIP]")), ['op("rack")'])
        self.assertEqual(operations(source("[op(m) for (m,) in [('Region',)]]")), ['op("Region")'])
        self.assertEqual(operations(source("[op(m) for (m) in ['Region']]")), ['op("Region")'])
        self.assertEqual(unreadable(source("[op(m) for m, in ['ab']]")), '"ab" doesn\'t unpack into m')

    def test_a_list_the_module_changes_after_assigning_it_isn_t_read(self):
        def changed(change):
            return f"OPS = [op('a')]\n{change}\n\nclass Migration:\n    operations = OPS\n"

        for change, line in [
            ("OPS += [op('b')]", 2),
            ("OPS.append(op('b'))", 2),
            ("OPS[0] = op('b')", 2),
            ("A = OPS = []", 2),
            ("del OPS", 2),
            ("if FLAG: OPS = []", 2),
            ("if FLAG:\n    pass\nelse:\n    OPS = []", 5),
            ("for OPS in ([],):\n    pass", 2),
        ]:
            self.assertEqual(
                unreadable(changed(change)), f"OPS may be changed at line {line}, after it is assigned", change
            )
        # A reassignment reads the value it is built from.
        self.assertEqual(operations(changed("OPS = OPS + [op('b')]")), ['op("a")', 'op("b")'])

    def test_a_comprehension_binds_only_literals_and_an_alias_sees_its_list_s_changes(self):
        def one(written):
            return f"class Migration:\n    operations = {written}\n"

        self.assertEqual(unreadable(one("[op(n) for n in [make_name()]]")), "make_name() isn't a literal")
        self.assertEqual(unreadable(one("[op(n) for n, m in [('a', make())]]")), '("a", make()) isn\'t a literal')

        def aliased(change):
            return (
                f"OPS = [op('a')]\nALIAS = OPS\nCOPY = [*OPS]\n{change}\n\n"
                "class Migration:\n    operations = ALIAS + COPY\n"
            )

        self.assertEqual(
            unreadable(aliased("OPS.append(op('b'))")), "OPS may be changed at line 4, after it is assigned"
        )
        # Rebinding the name leaves the list the alias holds as it was.
        self.assertEqual(operations(aliased("OPS = []")), ['op("a")', 'op("a")'])

    def test_reading_a_list_takes_a_bounded_number_of_steps(self):
        models = ", ".join(f"'m{n}'" for n in range(100))
        source = (
            f"N = ({models},)\n\nclass Migration:\n"
            "    operations = [op(a) for a in N for b in N for c in N if a == 'absent']\n"
        )
        self.assertEqual(unreadable(source), "reading it takes more than 100000 steps")
        # Empty lists concatenated: every list read is a step.
        lines = ["A0 = []"] + [f"A{n} = {' + '.join([f'A{n - 1}'] * 10)}" for n in range(1, 8)]
        source = "\n".join(lines) + "\n\nclass Migration:\n    operations = A7\n"
        self.assertEqual(unreadable(source), "reading it takes more than 100000 steps")


def named_call(name, line):
    return Call(Name(name), [], [], line)


class ResolvesNames(unittest.TestCase):
    def test_helpers_inline_through_one_another_but_never_into_themselves(self):
        source = (
            "from django.db import models\n\ndef _id():\n    return models.UUIDField(primary_key=True)\n\n"
            "def _key():\n    return _id()\n\ndef _loop():\n    return _loop()\n"
        )
        module = parse(source, "m.py", "app.migrations")
        # A call before the helper is defined can't use it.
        self.assertEqual(resolve(named_call("_id", 1), module), named_call("_id", 1))
        key = resolve(named_call("_key", 20), module)
        self.assertEqual((loader.path(key.function), key.line), ("django.db.models.UUIDField", 20))
        self.assertEqual(loader.path(resolve(named_call("_loop", 20), module).function), "_loop")

    def test_helpers_that_double_at_every_step_stay_calls_within_the_budget(self):
        source = "from django.db import models\n\ndef h0():\n    return models.TextField()\n"
        for step in range(1, 41):
            source += f"\ndef h{step}():\n    return f(h{step - 1}(), h{step - 1}())\n"
        module = parse(source, "m.py", "app.migrations")
        line = len(source.splitlines()) + 1
        # Fully inlined, it would have 2^40 nodes; past the budget it stays the call it was.
        self.assertEqual(resolve(named_call("h40", line), module), named_call("h40", line))
        # A small helper still inlines within the same file.
        self.assertEqual(loader.path(resolve(named_call("h3", line), module).function), "f")
        self.assertLess(HELPER_DEPTH, HELPER_BUDGET)

    def test_a_chain_of_helpers_deeper_than_the_limit_stays_a_call(self):
        chain = 5_000
        source = "from django.db import models\n\ndef h0():\n    return models.TextField()\n"
        for step in range(1, chain + 1):
            source += f"\ndef h{step}():\n    return h{step - 1}()\n"
        module = parse(source, "m.py", "app.migrations")
        line = len(source.splitlines()) + 1
        self.assertEqual(resolve(named_call(f"h{chain}", line), module), named_call(f"h{chain}", line))
        # A chain of HELPER_DEPTH helpers, the most inlined, reaches its field.
        short = resolve(named_call(f"h{HELPER_DEPTH - 1}", line), module)
        self.assertEqual(loader.path(short.function), "django.db.models.TextField")


def migration(app, name, dependencies=(), replaces=()):
    return Migration(app, name, f"{app}/migrations/{name}.py", 1, list(dependencies), list(replaces))


def names(ordered):
    return [f"{each.app}.{each.name}" for each in ordered]


class OrdersMigrations(unittest.TestCase):
    def test_follows_dependencies_across_apps_and_first_and_latest(self):
        notes = []
        on = Dependency.migration
        ordered = order(
            [
                migration("orders", "0001_initial", [Dependency.first("shop"), on("auth", "0012_x")]),
                migration("orders", "0002_more", [on("orders", "0001_initial"), Dependency.latest("shop")]),
                migration("shop", "0001_initial"),
                migration("shop", "0002_price", [on("shop", "0001_initial")]),
                migration("shop", "0003_gone", [on("shop", "0002_price"), on("shop", "0009_missing")]),
            ],
            notes,
        )
        self.assertEqual(
            names(ordered),
            ["shop.0001_initial", "orders.0001_initial", "shop.0002_price", "shop.0003_gone", "orders.0002_more"],
        )
        self.assertEqual(notes, ["shop/migrations/0003_gone.py depends on shop.0009_missing, which the app doesn't have"])

    def test_a_squashed_migration_stands_in_for_those_it_replaces(self):
        on = Dependency.migration
        ordered = order(
            [
                migration("shop", "0001_initial"),
                migration("shop", "0002_price", [on("shop", "0001_initial")]),
                migration("shop", "0001_squashed_0002_price", [], [("shop", "0001_initial"), ("shop", "0002_price")]),
                migration("shop", "0003_sku", [on("shop", "0002_price")]),
                migration("orders", "0001_initial", [on("shop", "0001_initial")]),
            ],
            [],
        )
        self.assertEqual(names(ordered), ["shop.0001_squashed_0002_price", "orders.0001_initial", "shop.0003_sku"])

    def test_a_cycle_fails_naming_its_migrations(self):
        on = Dependency.migration
        with self.assertRaises(ValueError) as raised:
            order([migration("a", "0001", [on("b", "0001")]), migration("b", "0001", [on("a", "0001")])], [])
        self.assertEqual(str(raised.exception), "The migrations' dependencies form a cycle among a.0001, b.0001")

    def test_swapper_dependencies_name_the_model_s_app_and_its_version(self):
        source = (
            "import swapper\nfrom django.db import migrations\n\nclass Migration(migrations.Migration):\n"
            "    dependencies = [\n"
            "        swapper.dependency('pages', 'Page'),\n"
            "        swapper.dependency('pages', 'Page', version='__latest__'),\n"
            "        swapper.dependency('pages', 'Page', '__first__'),\n"
            "        swapper.dependency('pages', 'Page', ''),\n"
            "        swapper.dependency('pages', 'Page', '0002_slug'),\n"
            "        swapper.dependency('blog', 'Post'),\n"
            "        swapper.dependency('pages', 'Page', version=TARGET),\n"
            "    ]\n"
        )
        notes = []

        def swappable(setting):
            return "news.Story" if setting == "BLOG_POST_MODEL" else None

        read_migration = loader.read(
            App("links", "links"), "0001_initial", "links/migrations/0001_initial.py", source, swappable, notes
        )
        self.assertEqual(
            read_migration.dependencies,
            [
                Dependency.first("pages"),
                Dependency.latest("pages"),
                Dependency.first("pages"),
                Dependency.first("pages"),
                Dependency.migration("pages", "0002_slug"),
                Dependency.first("news"),
            ],
        )
        # A version that isn't a literal is passed over, never guessed.
        self.assertEqual(
            notes,
            [
                'links/migrations/0001_initial.py:4: dependencies lists swapper.dependency("pages", "Page", '
                "version=TARGET), not an (app, migration) pair; it is passed over"
            ],
        )


class FindsApps(unittest.TestCase):
    def test_apps_are_directories_with_a_migrations_package(self):
        files = sorted(
            [
                "shop/migrations/0001_initial.py",
                "shop/migrations/__init__.py",
                "shop/migrations/_helpers.py",
                "alembic/migrations/env.py",
                "migrations/0001.py",
                "migrations/__init__.py",
            ]
        )
        self.assertEqual(discover(files), {"shop": ["shop/migrations/0001_initial.py"]})

    def test_globs_ending_in_a_double_star_match_their_directory(self):
        globs = Globs(list(DEFAULT_EXCLUDE))
        self.assertTrue(globs.matches("tests"))
        self.assertTrue(globs.matches("wagtail/test/testapp"))
        self.assertFalse(globs.matches("wagtail/contrib/forms"))
        apps = Globs(["wagtail/*"])
        self.assertTrue(apps.matches("wagtail/images") and not apps.matches("wagtail"))

    def test_globs_match_without_backtracking(self):
        # A regular expression of these wildcards would try exponentially many ways to fail.
        self.assertFalse(Globs(["*a" * 25 + "b"]).matches("a" * 60))
        self.assertTrue(Globs(["**/a/**/b?"]).matches("x/a/y/z/bc"))
        self.assertFalse(Globs(["a/*"]).matches("a/b/c"))

    def test_an_app_config_label_names_the_app(self):
        source = (
            "from django.apps import AppConfig\n\nclass Other(AppConfig):\n    label = 'x'\n\n"
            "class Core(AppConfig):\n    name = 'shop.core'\n    label = 'shopcore'\n    default = True\n"
        )
        self.assertEqual(label("shop/core", ("shop/core/apps.py", source)), "shopcore")
        self.assertEqual(label("shop/core", None), "core")


class KnowsColumnTypes(unittest.TestCase):
    def test_column_types_follow_each_backend(self):
        def call(**kwargs):
            return Call(Name("f"), [], list(kwargs.items()), 1)

        money = call(max_digits=Number("12"), decimal_places=Number("3"))
        self.assertEqual(database_type("DecimalField", money, Backend.POSTGRESQL), "numeric(12, 3)")
        self.assertEqual(database_type("DecimalField", money, Backend.SQLITE), "decimal")
        self.assertEqual(database_type("EmailField", call(), Backend.MYSQL), "varchar(254)")
        self.assertEqual(database_type("DateTimeField", call(), Backend.MYSQL), "datetime(6)")
        self.assertEqual(database_type("BigAutoField", call(), Backend.SQLITE), "integer")
        self.assertEqual(related_type("BigAutoField", call(), Backend.SQLITE), "bigint")
        self.assertEqual(related_type("AutoField", call(), Backend.MYSQL), "integer")
        base = Call(Name("django.db.models.CharField"), [], [("max_length", Number("20"))], 1)
        array = call(base_field=base, size=Number("3"))
        self.assertEqual(database_type("ArrayField", array, Backend.POSTGRESQL), "varchar(20)[3]")
        self.assertIsNone(database_type("ArrayField", array, Backend.MYSQL))
        self.assertEqual(database_type("PointField", call(srid=Number("3857")), Backend.POSTGRESQL), "geometry(POINT,3857)")

    def test_only_django_s_own_classes_are_known(self):
        self.assertEqual(django_class("django.db.models.CharField"), "CharField")
        self.assertEqual(django_class("django.db.models.fields.related.ForeignKey"), "ForeignKey")
        self.assertEqual(django_class("django.contrib.postgres.fields.ArrayField"), "ArrayField")
        self.assertIsNone(django_class("shop.fields.MoneyField"))
        self.assertIsNone(django_class("django.db.models.Index"))
        self.assertEqual(known("ForeignKey"), "ForeignKey")
        self.assertIsNone(known("Nope"))


if __name__ == "__main__":
    unittest.main()
