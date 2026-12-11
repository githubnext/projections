# Answers every case of packages/schemas/fixtures/token-estimates.json (the file is the argument) with the Python module
# as the runner gives it, and prints the answers as JSON: each case's `expected` and `pieces`, or its `error`.
import json
import sys

from projections import estimate_tokens
from projections._tokens import _token_pieces

answers = {}
for case in json.load(open(sys.argv[1], encoding="utf8"))["cases"]:
    try:
        answer = {"expected": estimate_tokens(case["text"], estimator=case["estimator"], family=case.get("family"))}
        answer["pieces"] = _token_pieces(case["text"], case["estimator"])
    except ValueError as error:
        answer = {"error": str(error)}
    answers[case["id"]] = answer
print(json.dumps(answers))
