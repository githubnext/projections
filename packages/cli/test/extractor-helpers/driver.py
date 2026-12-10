# Runs one case of packages/schemas/fixtures/extractor-helpers.json (its JSON is the argument) through the
# `projections` Python module, as an extractor imports it: the accessors' values, what the methods named in `calls`
# return, what the `checks` return, or the extraction on stdout (after the `checks` and `warnings`), the failure report
# `fail` writes, or
# `error: <message>` on stderr. extractor-helpers.test.mjs runs it with the module on PYTHONPATH.
import json
import re
import sys

case = json.loads(sys.argv[1])
try:
    import projections

    if "accessors" in case:
        values = {name: getattr(projections.request, re.sub("([A-Z])", r"_\1", name).lower()) for name in case["accessors"]}
        sys.stdout.write(json.dumps(values, ensure_ascii=False))
    elif "calls" in case:
        values = {name: getattr(projections.request, re.sub("([A-Z])", r"_\1", name).lower())() for name in case["calls"]}
        sys.stdout.write(json.dumps(values, ensure_ascii=False))
    else:
        checked = [
            getattr(projections.request, re.sub("([A-Z])", r"_\1", name).lower())(argument)
            for name, argument in case.get("checks", [])
        ]
        for warning in case.get("warnings", []):
            projections.warn(warning)
        if "fail" in case:
            projections.fail(*case["fail"])
        if "result" in case:
            projections.result(**case["result"])
        else:
            sys.stdout.write(json.dumps(checked, ensure_ascii=False))
except Exception as error:
    sys.stderr.write(f"error: {error}\n")
    sys.exit(1)
