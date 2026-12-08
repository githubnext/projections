---
section: authoring
---

- **`projections enforce --sarif FILE` writes structural verification as SARIF 2.1.0, for GitHub code scanning** (#PR). Each unexcepted violation is a result at the code its evidence cites (the first file its relationships, then its entities, cite, with the line), else at its rule in the rules file; stale and loose exceptions, erring and inconclusive rules, and rules that couldn't be enforced are results too. Each result's fingerprint is its rule and the violation's keys, not its file or line, so an alert follows the code when it moves. `show --all --sarif FILE` writes the same for the projection step. The text and the verification document now say where each violation is, too (`location`). See [SARIF and code scanning](docs/guides/structural-verification.md#sarif-and-code-scanning).
