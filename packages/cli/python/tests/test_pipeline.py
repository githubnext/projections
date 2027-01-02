"""Tests of the `projections` module's pipeline, generated values and test helpers: python3 -m unittest discover -s
packages/cli/python/tests. The conformance suite holds the pipeline's composition, the preservation harness and a stage's
failure summary to the other SDKs' (npm run tools -- test sdk-conformance)."""

import copy
import gc
import json
import os
import shutil
import sys
import tempfile
import unittest
import weakref
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

import projections  # noqa: E402
from projections import Context, Graph, Guarantee, Pipeline, Stage, StageFailedError, basis, basis_digest, generations  # noqa: E402
from projections import _report  # noqa: E402
from projections.testing import UPDATE_GOLDEN, compose, fixture_request, isolated, match_golden  # noqa: E402


def summary(error):
    chosen = _report._SUMMARIES[0]
    _report._SUMMARIES[0] = "sdk"
    try:
        return _report._failure_summary(error)
    finally:
        _report._SUMMARIES[0] = chosen


class PipelineTest(unittest.TestCase):
    def test_stage_names_are_the_namespace_and_each_key(self):
        names = projections.stage_names("prisma", TABLES="tables", SOFT_DELETE="soft-delete")
        self.assertEqual((names.TABLES, names.SOFT_DELETE), ("prisma/tables", "prisma/soft-delete"))
        with self.assertRaisesRegex(ValueError, "Invalid stage name"):
            projections.stage_names("prisma", TABLES="Tables")

    def test_a_teams_stage_draws_outside_the_reserved_namespaces(self):
        graph = Graph(["prisma"])
        graph.draw({"id": "audit:orders", "kind": "audit", "label": "orders", "data": {"retained": 30}})
        with self.assertRaisesRegex(ValueError, "reserved by the built-in"):
            graph.draw({"id": "prisma:orders", "kind": "table", "label": "orders"})
        graph.entity({"id": "prisma:orders", "kind": "table", "label": "orders"})
        graph.connect({"kind": "audits", "from": "audit:orders", "to": "prisma:orders"})
        self.assertEqual([entity["id"] for entity in graph.entities()], ["audit:orders", "prisma:orders"])
        self.assertEqual(graph.relationships()[0]["id"], "audits:audit:orders->prisma:orders")
        with self.assertRaisesRegex(ValueError, "identifies different endpoints"):
            graph.connect({"id": "audits:audit:orders->prisma:orders", "kind": "audits", "from": "x", "to": "y"})
        with self.assertRaisesRegex(TypeError, "JSON object"):
            graph.entity({"id": "a:b", "kind": "k", "label": "l", "data": [1]})

    def test_entries_gain_steps_until_reach_seals_them_and_are_drawn_when_it_ends(self):
        def reach(context):
            context.seal_entries()
            context.analysis.extend(step for entry in context.entries() for step in entry.steps)

        context = Context([])
        entry = context.add_entry("route", "GET /orders", "GET /orders", {}, ["list"])
        context.add_entry("route", "GET /orders", "ignored", {}, ["list", "count"])
        Pipeline([Stage("http/reach", reach)]).run(context)
        self.assertEqual(entry.steps, ["list", "count"])
        self.assertEqual(context.analysis, ["list", "count"])
        self.assertEqual(context.graph.entities(), [{"id": "route:GET /orders", "kind": "route", "label": "GET /orders", "data": {}}])
        with self.assertRaisesRegex(RuntimeError, "after reach"):
            entry.run("more")

    def test_a_failed_stage_is_named_in_the_sdks_words_alone(self):
        def leaks(_context):
            raise KeyError("Authorization: Bearer s3cr3t")

        with self.assertRaises(StageFailedError) as raised:
            Pipeline([Stage("shop/fetch", leaks)]).run(Context(None))
        self.assertIsInstance(raised.exception.__cause__, KeyError)
        self.assertEqual(summary(raised.exception), 'Stage "shop/fetch" failed with KeyError')
        self.assertEqual(
            _report._failure_said(raised.exception)[1],
            [{"id": "sdk.stage-failed-with-type", "args": {"stage": '"shop/fetch"', "type": "KeyError"}}],
        )
        # An error whose class can't be asked is no stage's failure, and the summary still says what it can.
        class Hiding(Exception):
            @property
            def __class__(self):
                raise RuntimeError("asked")

        self.assertEqual(summary(Hiding()), "The extractor failed with Hiding")
        # An error that only says the words is no stage's failure.
        self.assertEqual(summary(StageFailedError("shop/fetch")), "The extractor failed with StageFailedError")
        # A handled failure is freed, with all it holds.
        failure = weakref.ref(raised.exception)
        del raised
        gc.collect()
        self.assertIsNone(failure())

    def test_guarantees_are_the_extractor_then_guarantee_then_each_key(self):
        names = projections.guarantees("prisma", TABLES_READ="tables-read", USES_DRAWN="uses-drawn")
        self.assertEqual((names.TABLES_READ, names.USES_DRAWN), ("prisma/guarantee/tables-read", "prisma/guarantee/uses-drawn"))
        with self.assertRaisesRegex(ValueError, "not `prisma` and `TablesRead`"):
            projections.guarantees("prisma", TABLES_READ="TablesRead")
        for extractor in ("Prisma", ""):
            with self.assertRaisesRegex(ValueError, f"not `{extractor}` and ``"):
                projections.guarantees(extractor)

    def test_a_replacement_keeps_every_check_the_stage_it_replaces_declares(self):
        stripped = projections.guarantee("typescript-public-api", "internal-stripped")
        checks = [Guarantee(stripped, lambda context: "strip" in context.analysis), Guarantee(stripped, lambda context: "audit" in context.analysis)]
        defaults = Pipeline([Stage("strip", lambda context: context.analysis.append("strip"), checks)])
        wrapped = defaults.replace("strip", Stage("wrapped", lambda context: context.analysis.append("strip"), [stripped]))
        with self.assertRaisesRegex(RuntimeError, "`wrapped` gives `typescript-public-api/guarantee/internal-stripped`, which doesn't hold"):
            wrapped.run(Context([]))
        context = Context(["audit"])
        wrapped.run(context)
        self.assertEqual(context.analysis, ["audit", "strip"])

    def test_a_stage_declares_a_list_of_guarantees(self):
        with self.assertRaisesRegex(TypeError, "a list of guarantees"):
            Stage("uses", lambda _context: None, needs=projections.guarantee("prisma", "tables-read"))


class GeneratedValuesTest(unittest.TestCase):
    def test_a_basis_hashes_its_parts_but_the_model_and_says_what_is_wrong(self):
        made = basis({"source": "text", "model": "gpt-x"})
        self.assertEqual(made["model"], "gpt-x")
        self.assertTrue(made["source"].startswith("sha256:"))
        self.assertEqual(basis_digest(made), basis_digest(dict(reversed(made.items()))), "the digest is of canonical JSON")
        with self.assertRaisesRegex(ValueError, "A basis has 1 to 16 parts, not 0"):
            basis({})
        with self.assertRaisesRegex(ValueError, 'Basis part "2x"'):
            basis({"2x": "a"})
        with self.assertRaisesRegex(ValueError, "Basis part model is kept verbatim"):
            basis({"model": "m" * 257})

    def test_the_store_reuses_a_value_for_the_same_path_and_basis(self):
        made = basis({"source": "text"})
        directory = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, directory)
        store = os.path.join(directory, "generations.jsonl")
        with open(store, "w", encoding="utf-8") as file:
            file.write(json.dumps({"path": "summary", "basis": basis_digest(made), "value": None}) + "\n{damaged\n")
        stored = generations({"generations": {"file": store}})
        self.assertEqual(stored.size, 1)
        self.assertIsNone(stored.generate("summary", made, lambda: "generated"), "a stored null is reused")
        self.assertEqual(stored.generate("other", made, lambda: "generated"), "generated")
        self.assertEqual(generations({"generations": {"file": os.path.join(directory, "missing")}}).size, 0)
        self.assertEqual(generations({}).size, 0)


class TestingTest(unittest.TestCase):
    def test_a_fixture_request_lists_the_fixtures_files(self):
        directory = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, directory)
        with open(os.path.join(directory, "schema.prisma"), "w", encoding="utf-8") as file:
            file.write("model Order {}\n")
        request = fixture_request(directory, inputs={"schema": "schema.prisma"})
        self.assertEqual((request.files(), request.inputs, request.trusted), (["schema.prisma"], {"schema": "schema.prisma"}, False))
        self.assertTrue(isolated(lambda: request.subject_exists("schema.prisma")))
        self.assertEqual(isolated(lambda: projections.extraction()), {"protocolVersion": 0, "schema": "graph/v0", "entities": [], "relationships": []})

    def test_a_golden_file_is_written_on_request_and_compared_otherwise(self):
        directory = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, directory)
        golden = os.path.join(directory, "golden", "extraction.json")
        with self.assertRaisesRegex(AssertionError, "No golden file"):
            match_golden(golden, {"a": 1})
        with mock.patch.dict(os.environ, {UPDATE_GOLDEN: "1"}):
            match_golden(golden, {"a": 1})
        match_golden(golden, {"a": 1})
        with self.assertRaisesRegex(AssertionError, "differs from the value"):
            match_golden(golden, {"a": 2})

    def test_compose_returns_what_the_extension_adds_and_its_exception_to_preservation(self):
        built_in = {"protocolVersion": 0, "schema": "graph/v0", "entities": [{"id": "a", "kind": "k", "label": "A"}], "relationships": []}
        extended = {**built_in, "entities": [{"id": "a", "kind": "k", "label": "A, renamed"}, {"id": "b", "kind": "k", "label": "B"}]}
        with self.assertRaisesRegex(ValueError, "The extension changed built-in item a"):
            compose(lambda: built_in, lambda: extended)
        composed = compose(lambda: built_in, lambda: extended, equivalent=lambda old, new: old["id"] == new["id"])
        self.assertEqual(composed.added, ["b"])
        for entity in [{"id": "a", "kind": "k"}, {"id": "a", "kind": "k", "label": "A", "data": []}, {"id": "a", "kind": "k", "label": "A", "confidence": "bogus"}]:
            with self.assertRaisesRegex(ValueError, "not well formed"):
                compose(lambda: built_in, lambda entity=entity: {**built_in, "entities": [entity]})

    def test_compose_keeps_its_own_copies_of_what_the_runs_return(self):
        # Every run returns one document, and the second changes what is nested in it, as a cache shared between runs
        # might: compose must have kept the first runs' as they were.
        shared = {"protocolVersion": 0, "schema": "graph/v0", "entities": [{"id": "a", "kind": "k", "label": "A", "data": {"n": [1]}}], "relationships": []}
        runs = []

        def extend():
            runs.append(True)
            if len(runs) > 1:
                shared["entities"][0]["data"]["n"].append(2)
            return shared

        with self.assertRaisesRegex(ValueError, "The extension is not deterministic"):
            compose(lambda: shared, extend)


if __name__ == "__main__":
    unittest.main()
