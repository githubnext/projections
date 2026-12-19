"""The Python module's conformance driver (docs/contracts/extractors.md#conformance): reads one case,
`{"family", "case"}`, on stdin and writes `{"value"}` or `{"error"}` on stdout, with the module on PYTHONPATH as the
runner gives it. A protocol case runs as an extractor does, in a process of its own with the request on stdin, so
`result()` and `fail()` write and exit as they do for the runner. Not part of the module the runner ships."""

import io
import json
import os
import re
import subprocess
import sys

CASE = "PROJECTIONS_CONFORMANCE_CASE"


def _snake(name):
    return re.sub("([A-Z])", r"_\1", name).lower()


def _extract(case):
    import projections

    if "accessors" in case:
        values = {name: getattr(projections.request, _snake(name)) for name in case["accessors"]}
        sys.stdout.write(json.dumps(values, ensure_ascii=False))
        return
    checked = [getattr(projections.request, _snake(name))(argument) for name, argument in case.get("checks", [])]
    for warning in case.get("warnings", []):
        projections.warn(warning)
    if "fail" in case:
        projections.fail(*case["fail"])
    if "result" in case:
        projections.result(**case["result"])
    else:
        sys.stdout.write(json.dumps(checked, ensure_ascii=False))


def _protocol(case):
    given = case["stdinText"] if "stdinText" in case else json.dumps(case["stdin"])
    run = subprocess.run(
        [sys.executable, __file__, "--extract"],
        input=given.encode("utf-8"),
        capture_output=True,
        env={**os.environ, CASE: json.dumps(case), "PYTHONIOENCODING": "utf8"},
        check=False,
    )
    stdout = run.stdout.decode("utf-8")
    # Python writes stderr in text mode, which ends each line with \r\n on Windows.
    stderr = run.stderr.decode("utf-8").replace("\r\n", "\n")
    # fail() writes its report on stdout and exits with status 1; anything else that writes exits with 0.
    expected = 1 if "fail" in case else 0
    if run.returncode == expected and stdout:
        return {"value": json.loads(stdout)}
    # An error is its message only from an extractor that failed and wrote nothing: one that also wrote, or exited 0,
    # broke the protocol, and the case says so.
    error = re.search(r"^error: (.*)$", stderr, re.MULTILINE) if run.returncode != 0 and not stdout else None
    if error:
        return {"error": error[1]}
    return {"error": f"the extractor exited with {run.returncode}, stdout {json.dumps(stdout)}: {stderr}"}


def _round_trip(case):
    import projections

    if case["message"] == "request":
        return {"value": dict(projections.read_request(io.StringIO(json.dumps(case["value"]))))}
    return {"value": json.loads(json.dumps(case["value"]))}


def _contract(case):
    from projections import _contract

    return {"value": getattr(_contract, _snake(case["name"]).upper(), None)}


def _tokens(case):
    from projections import estimate_tokens
    from projections._tokens import _token_pieces

    expected = estimate_tokens(case["text"], estimator=case["estimator"], family=case.get("family"))
    return {"value": {"expected": expected, "pieces": _token_pieces(case["text"], case["estimator"])}}


def _failures(case):
    run = subprocess.run(
        [sys.executable, __file__, "--failure"],
        input=json.dumps(case["stdin"]).encode("utf-8"),
        capture_output=True,
        env={**os.environ, CASE: json.dumps(case), "PYTHONIOENCODING": "utf8"},
        check=False,
    )
    return {"value": {"exit": run.returncode, "report": json.loads(run.stdout.decode("utf-8"))}}


def _failing(case):
    import projections

    projections.request.root  # noqa: B018 - reading the request is the point
    for warning in case.get("warnings", []):
        projections.warn(warning)
    if "fail" in case:
        projections.fail(*case["fail"])
    # Each message caused by the next, as Python chains exceptions.
    error = None
    for message in reversed(case["raise"]):
        raised = RuntimeError(message)
        raised.__cause__ = error
        error = raised
    raise error


FAMILIES = {
    "protocol": _protocol,
    "round-trip": _round_trip,
    "failures": _failures,
    "contract": _contract,
    "tokens": _tokens,
}

if __name__ == "__main__":
    if "--failure" in sys.argv:
        _failing(json.loads(os.environ[CASE]))
    elif "--extract" in sys.argv:
        try:
            _extract(json.loads(os.environ[CASE]))
        except Exception as error:  # noqa: BLE001 - every error is the case's message
            sys.stderr.write(f"error: {error}\n")
            sys.exit(1)
    else:
        given = json.load(sys.stdin)
        family = FAMILIES.get(given["family"])
        try:
            answer = family(given["case"]) if family else {"error": f"this driver has no family {given['family']}"}
        except Exception as error:  # noqa: BLE001 - every error is the case's message
            answer = {"error": str(error)}
        sys.stdout.write(json.dumps(answer, ensure_ascii=False))
