"""Tests of the `projections` module's tool runner: python3 -m unittest discover -s packages/cli/python/tests."""

import json
import os
import shutil
import signal
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

import projections  # noqa: E402
from projections import Request, ToolFailedError, ToolNotStartedError, ToolOutputTooLargeError  # noqa: E402
from projections import _report  # noqa: E402
from projections._contract import MAX_STDOUT  # noqa: E402
from projections._tools import _check_batch_arguments, _size, _tail  # noqa: E402


def request_for(root, execution=None, trusted=True):
    """A request for an empty revision at `root`, trusted unless `trusted` is false, with `execution` settings."""
    definition = {"id": "tools", "extractor": "tools", "execution": execution or {}}
    return Request(
        {
            "protocolVersion": 0,
            "projection": {"id": "tools", "definition": definition},
            "repository": {"root": root, "mode": "materialized"},
            "capabilities": {"trusted": trusted, "network": False},
        }
    )


def python(script, *arguments):
    """This Python running `script` with `arguments`, as a tool."""
    return sys.executable, ["-c", script, *arguments]


def summary(error, summaries="sdk"):
    """`error`'s failure summary, as `summaries` share it."""
    chosen = _report._SUMMARIES[0]
    _report._SUMMARIES[0] = summaries
    try:
        return _report._failure_summary(error)
    finally:
        _report._SUMMARIES[0] = chosen


def words(error, summaries="sdk"):
    """`error`'s failure summary's words, the SDKs' messages, as `summaries` share it."""
    chosen = _report._SUMMARIES[0]
    _report._SUMMARIES[0] = summaries
    try:
        return _report._failure_said(error)[1]
    finally:
        _report._SUMMARIES[0] = chosen


def caused(message, error):
    """An error with `message`, raised from `error`."""
    raised = RuntimeError(message)
    raised.__cause__ = error
    return raised


class ToolTest(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="projections-tools-")
        self.addCleanup(shutil.rmtree, self.root, True)

    def failed(self, request, tool, arguments=(), **options):
        """The `ToolError` running `tool` with `arguments` raises."""
        with self.assertRaises(projections.ToolError) as raised:
            request.run(tool, arguments, **options)
        return raised.exception

    def test_batch_arguments_with_shell_syntax_are_refused_without_their_contents_on_every_os(self):
        for program in ("tool.cmd", "tool.BAT", r"C:\tools\tool.CmD"):
            for character in '"%&|<>^!\r\n':
                with self.subTest(program=program, character=repr(character)):
                    with self.assertRaises(ValueError) as raised:
                        _check_batch_arguments(program, ["plain", f"private{character}value"])
                    message = str(raised.exception)
                    self.assertTrue(message.startswith("Argument 2 of a batch file holds a character cmd.exe reads as syntax"))
                    self.assertNotIn("private", message)

    def test_batch_arguments_without_shell_syntax_and_native_arguments_are_allowed(self):
        for program in ("tool.cmd", "tool.bat"):
            _check_batch_arguments(program, ["", "with spaces", "with\ttabs", "C:\\path with spaces\\", "é"])
        for program in ("tool.exe", "tool.cmd.exe", "tool"):
            _check_batch_arguments(program, ['"%&|<>^!\r\n'])

    def test_windows_batch_arguments_are_checked_before_starting(self):
        with mock.patch("projections._tools.os.name", "nt"), mock.patch("projections._tools.subprocess.Popen") as popen:
            with self.assertRaisesRegex(ValueError, "Argument 2 of a batch file"):
                request_for(self.root).run("tool.CMD", ["plain", "private&value"])
            popen.assert_not_called()

    @unittest.skipUnless(os.name == "nt", "Windows executable lookup")
    def test_windows_bare_names_do_not_resolve_to_batch_files_through_pathext(self):
        tool = "projections-batch-only"
        with open(os.path.join(self.root, tool + ".cmd"), "w", encoding="utf-8") as file:
            file.write("@exit /b 0\n")
        environment = {"PATH": self.root, "PATHEXT": ".CMD"}
        with mock.patch.dict(os.environ, environment):
            with self.assertRaises(ToolNotStartedError):
                request_for(self.root).run(tool, ["private&value"], environment=environment)

    @unittest.skipIf(os.name == "nt", "a POSIX executable")
    def test_a_posix_program_named_as_a_batch_file_keeps_its_literal_arguments(self):
        tool = os.path.join(self.root, "tool.cmd")
        with open(tool, "w", encoding="utf-8") as file:
            file.write('#!/bin/sh\nprintf "%s" "$1"\n')
        os.chmod(tool, 0o700)
        literal = '"%&|<>^!\r\n'
        self.assertEqual(request_for(self.root).run(tool, [literal]).stdout, literal)

    def test_a_tool_gets_its_arguments_as_they_are_never_through_a_shell(self):
        literal = "a; echo pwned $(id) `id` * > out | x"
        output = request_for(self.root).run(*python("import sys; sys.stdout.write(sys.argv[1])", literal))
        self.assertEqual(output.stdout, literal)

    def test_a_tools_stdout_is_bounded_by_the_definitions_limit_and_its_own(self):
        writes = python("import sys; sys.stdout.write('x' * 100)")
        over = self.failed(request_for(self.root, {"maxOutputBytes": 10}), *writes)
        self.assertIsInstance(over, ToolOutputTooLargeError)
        self.assertEqual((over.limit, over.written), (10, 100))
        limited = "wrote 100 bytes (100 bytes) to stdout, more than the extraction's limit of 10 bytes"
        self.assertIn(limited, summary(over))
        wide = request_for(self.root, {"maxOutputBytes": 1000})
        self.assertIsInstance(self.failed(wide, *writes, max_stdout=50), ToolOutputTooLargeError)
        self.assertEqual(len(wide.run(*writes, max_stdout=5000).stdout), 100)

    def test_a_tool_over_its_runs_own_max_stdout_is_told_to_raise_that_and_the_definitions_limit_only_when_it_must(self):
        wide = request_for(self.root, {"maxOutputBytes": 1000})

        def writes(count):
            return python(f"import sys; sys.stdout.write('x' * {count})")

        own = self.failed(wide, *writes(11), max_stdout=10)
        self.assertIsInstance(own, ToolOutputTooLargeError)
        self.assertEqual((own.limit, own.written, own.extraction_limit), (10, 11, 1000))
        self.assertEqual(
            summary(own),
            f"{sys.executable} wrote 11 bytes (11 bytes) to stdout, more than the command's limit of 10 bytes (10 bytes), "
            "which its max_stdout sets: set max_stdout to at least 11 (it may be up to the extraction's limit of 1000 "
            "bytes, 1000 bytes)",
        )
        both = self.failed(wide, *writes(2000), max_stdout=10)
        self.assertTrue(
            summary(both).endswith(
                "which its max_stdout sets: set max_stdout and execution.maxOutputBytes to at least 2000 "
                "(execution.maxOutputBytes may be up to 134217728, 128 MiB)"
            ),
            summary(both),
        )
        # A cap above the definition's limit doesn't bind.
        definition = self.failed(wide, *writes(2000), max_stdout=5000)
        self.assertEqual((definition.limit, definition.extraction_limit), (1000, None))
        self.assertIn("set execution.maxOutputBytes to at least 2000", summary(definition))

    def test_a_tool_that_does_not_start_says_which_and_only_that(self):
        missing = os.path.join(self.root, "no-such-tool")
        error = self.failed(request_for(self.root), missing, ["--token=s3cr3t"])
        self.assertIsInstance(error, ToolNotStartedError)
        self.assertEqual(summary(caused("Token s3cr3t failed", error)), f"Could not start {missing}")

    def test_a_tool_that_fails_says_how_it_ended_in_the_summary_and_what_it_said_only_in_its_message(self):
        script = "import sys; sys.stderr.write('Authorization: Bearer s3cr3t\\n'); sys.exit(3)"
        error = self.failed(request_for(self.root), *python(script, "--token=s3cr3t"))
        self.assertIsInstance(error, ToolFailedError)
        self.assertEqual(error.returncode, 3)
        self.assertIn("exited with exit code 3: Authorization: Bearer s3cr3t", str(error))
        for summaries in ("sdk", "messages"):
            said = summary(caused("Cannot fetch", error), summaries)
            self.assertTrue(said.endswith(f"{sys.executable} exited with exit code 3"), said)
            self.assertNotIn("s3cr3t", said)

    @unittest.skipIf(os.name == "nt", "a POSIX signal")
    def test_a_tool_a_signal_stopped_says_which(self):
        error = self.failed(request_for(self.root), *python("import os, signal; os.kill(os.getpid(), signal.SIGKILL)"))
        self.assertEqual(summary(error), f"{sys.executable} was stopped by SIGKILL")

    @unittest.skipIf(os.name == "nt", "a POSIX signal")
    def test_each_tool_is_recorded_with_its_purpose_its_directory_and_how_it_ended(self):
        request = request_for(self.root)
        request.run(*python("pass"), purpose="Listing the flags")
        self.failed(request, *python("import os, signal; os.kill(os.getpid(), signal.SIGKILL)"))
        self.failed(request, os.path.join(self.root, "missing-tool"))
        exited, ended, missing = projections._launch.started()[-3:]
        self.assertEqual(exited["purpose"], "Listing the flags")
        self.assertEqual((exited["program"], exited["directory"]), (sys.executable, os.path.abspath(self.root)))
        self.assertEqual((exited["outcome"], exited["exitCode"]), ("exited", 0))
        self.assertEqual((ended["outcome"], ended["reason"]), ("ended", f"ended by signal {signal.SIGKILL.value}"))
        self.assertNotIn("purpose", ended)
        self.assertEqual(missing["outcome"], "not-started")
        self.assertTrue(missing["reason"])

    def test_the_purpose_leads_either_summary_on_one_line_once_and_a_blank_one_is_none(self):
        def failing(purpose):
            script = "import sys; sys.stderr.write('Authorization: Bearer s3cr3t\\n'); sys.exit(1)"
            error = self.failed(request_for(self.root), *python(script), purpose=purpose)
            return caused("Cannot fetch the packages", error)

        ended = f"{sys.executable} exited with exit code 1"
        purposed = failing(" Fetching\n\tthe   packages ")
        self.assertEqual(summary(purposed), f"Fetching the packages failed: {ended}")
        shared = summary(purposed, "messages")
        self.assertEqual(shared, f"Fetching the packages failed: Cannot fetch the packages: {ended}")
        for blank in (None, "", " \n\t "):
            self.assertEqual(summary(failing(blank)), ended)

    def test_a_summary_cut_to_its_bound_has_no_words_which_would_say_more(self):
        def failing(purpose):
            return self.failed(request_for(self.root), *python("import sys; sys.exit(3)"), purpose=purpose)

        self.assertEqual(len(words(failing("Building"))), 2)
        cut = failing("Building " * 120)
        self.assertTrue(summary(cut).endswith("…"), summary(cut))
        self.assertIsNone(words(cut))

    def test_a_failed_tools_words_are_its_purpose_then_how_it_ended_as_the_sdks_messages(self):
        error = self.failed(request_for(self.root), *python("import sys; sys.exit(3)"), purpose=" Fetching\n the packages ")
        self.assertEqual(
            words(caused("Cannot fetch s3cr3t", error)),
            [
                {"id": "sdk.purpose-failed", "args": {"purpose": "Fetching the packages"}},
                {"id": "sdk.tool-exited", "args": {"tool": sys.executable, "code": 3}},
            ],
        )
        # Messages the extractor chose to share are its own words.
        self.assertIsNone(words(caused("Cannot fetch", error), "messages"))
        missing = os.path.join(self.root, "no-such-tool")
        unstarted = self.failed(request_for(self.root), missing)
        self.assertEqual(words(unstarted), [{"id": "sdk.tool-not-started", "args": {"tool": missing}}])
        over = self.failed(
            request_for(self.root, {"maxOutputBytes": 2000}), *python("import sys; sys.stdout.write('x' * 1500)"), max_stdout=1000
        )
        self.assertEqual(
            words(over),
            [
                {
                    "id": "sdk.tool-output-too-large",
                    "args": {
                        "tool": sys.executable,
                        "setting": "max_stdout",
                        "most": MAX_STDOUT,
                        "over": "command",
                        "written": 1500,
                        "limit": 1000,
                        "extraction": 2000,
                    },
                }
            ],
        )
        # A `ToolError` the SDK's runner didn't raise says its author's words, which have no message of ours.
        self.assertIsNone(words(projections.ToolError("It broke", "make", "make broke")))

    @unittest.skipIf(os.name == "nt", "a POSIX signal")
    def test_a_tool_a_signal_stopped_says_which_as_the_sdks_message(self):
        error = self.failed(request_for(self.root), *python("import os, signal; os.kill(os.getpid(), signal.SIGKILL)"))
        self.assertEqual(
            words(error), [{"id": "sdk.tool-stopped", "args": {"tool": sys.executable, "by": "name", "signal": "SIGKILL"}}]
        )
        self.assertEqual(
            words(ToolFailedError("make", -200, "", "")),
            [{"id": "sdk.tool-stopped", "args": {"tool": "make", "by": "number", "signal": 200}}],
        )

    def test_a_tool_gets_the_base_environment_the_granted_variables_and_its_own_alone(self):
        os.environ["PROJECTIONS_TEST_GRANTED"] = "granted"
        os.environ["PROJECTIONS_TEST_NOT_GRANTED"] = "leaked"
        self.addCleanup(os.environ.pop, "PROJECTIONS_TEST_GRANTED", None)
        self.addCleanup(os.environ.pop, "PROJECTIONS_TEST_NOT_GRANTED", None)
        request = request_for(self.root, {"environment": ["PROJECTIONS_TEST_GRANTED"]})
        script = "import json, os, sys; sys.stdout.write(json.dumps(dict(os.environ)))"
        shown = request.run(*python(script), environment={"OWN": "own"})
        environment = json.loads(shown.stdout)
        said = (environment["PROJECTIONS_TEST_GRANTED"], environment["OWN"], environment["TZ"])
        self.assertEqual(said, ("granted", "own", "UTC"))
        self.assertNotIn("PROJECTIONS_TEST_NOT_GRANTED", environment)

    def test_an_offline_run_passes_the_offline_variables_to_its_tools(self):
        offline = {
            "PIP_NO_INDEX": "1",
            "UV_OFFLINE": "1",
            "npm_config_offline": "true",
            "COREPACK_ENABLE_NETWORK": "0",
            "GIT_NO_LAZY_FETCH": "1",
        }
        for name, value in offline.items():
            os.environ[name] = value
            self.addCleanup(os.environ.pop, name, None)
        script = "import json, os, sys; sys.stdout.write(json.dumps(dict(os.environ)))"
        environment = json.loads(request_for(self.root).run(*python(script)).stdout)
        # Windows' variable names are case-insensitive, and Python lists them uppercased there.
        listed = str.upper if os.name == "nt" else str
        self.assertEqual({name: environment.get(listed(name)) for name in offline}, offline)

    def test_a_tool_runs_only_in_a_trusted_run_unless_it_runs_no_repository_code(self):
        untrusted = request_for(self.root, trusted=False)
        with self.assertRaisesRegex(PermissionError, "review it and pass --trust"):
            untrusted.run(*python(""))
        self.assertEqual(untrusted.run(*python("print('ok', end='')"), require_trust=False).stdout, "ok")

    def test_a_message_that_ends_with_its_causes_whole_message_says_only_its_own_words(self):
        script = "import sys; sys.stderr.write('token=s3cr3t\\n'); sys.exit(3)"
        error = self.failed(request_for(self.root), *python(script))
        ended = f"{sys.executable} exited with exit code 3"
        for separator in (" - ", "\n", "; ", " ", ": "):
            said = summary(caused(f"build failed{separator}{error}", error), "messages")
            self.assertEqual(said, f"build failed: {ended}")
        # Words that only end as a cause's message does are the author's own.
        self.assertEqual(summary(caused("Reading the schema", RuntimeError("a")), "messages"), "Reading the schema: a")
        wrote_e = self.failed(request_for(self.root), *python("import sys; sys.stderr.write('e\\n'); sys.exit(3)"))
        self.assertEqual(summary(caused("Reading the schema", wrote_e), "messages"), f"Reading the schema: {ended}")

    def test_a_message_that_holds_a_failed_tools_whole_message_keeps_only_the_words_before_it(self):
        script = "import sys; sys.stderr.write('token=s3cr3t\\n'); sys.exit(3)"
        error = self.failed(request_for(self.root), *python(script))
        ended = f"{sys.executable} exited with exit code 3"
        for wrapper in (f"Building failed ({error})", f"Building failed: {error}; retrying", f"Building failed ({error}) again"):
            self.assertEqual(summary(caused(wrapper, error), "messages"), f"Building failed: {ended}")
        self.assertEqual(summary(caused(str(error), caused("Building failed", error)), "messages"), f"Building failed: {ended}")
        # Words that only quote part of what the tool wrote are the author's own.
        self.assertEqual(summary(caused("Building failed (token)", error), "messages"), f"Building failed (token): {ended}")

    def test_a_size_is_said_in_whole_tenths_with_a_half_rounded_up_as_the_catalog_says_it(self):
        for count, said in {1310720: "1.3 MiB", 1153433: "1.1 MiB", 2097151: "2.0 MiB", 3 << 20: "3 MiB"}.items():
            self.assertEqual(_size(count), said)

    def test_a_standard_signal_is_named_where_the_platform_names_none(self):
        # As on Windows, whose signal module names neither SIGKILL nor most of the others.
        with mock.patch("projections._tools.signal.Signals", side_effect=ValueError):
            self.assertEqual(projections._tools._stopped_by(9), "SIGKILL")
            self.assertEqual(projections._tools._stopped_by(15), "SIGTERM")
            self.assertEqual(projections._tools._stopped_by(200), "signal 200")

    def test_only_the_end_of_a_tools_stderr_is_kept_from_the_start_of_a_line(self):
        self.assertEqual(_tail(b"one\ntwo\nthree\n", 8), "[earlier output omitted]\nthree\n")
        self.assertEqual(_tail(b"short\n", 8), "short\n")


if __name__ == "__main__":
    unittest.main()
