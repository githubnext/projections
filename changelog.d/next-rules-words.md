---
section: authoring
---

- **A structural rule's generated violation messages carry their words** (#1903). Each violation in a verification document whose message the rules comparator wrote (rather than a rule's own `message`) now has `words`: a list of the messages it said, each its ID in the comparator's English catalog ([`packages/comparators/rules/messages/en.json`](packages/comparators/rules/messages/en.json)) and its arguments, such as `{"id": "rules.relation-forbidden", "args": {"source": "web", "target": "db", "kind": "dependencies", …}}`, so a viewer can word it in their language. `message` keeps the same English and stays required; `verification/v0.json` gains `words` as an optional field.
