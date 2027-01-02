---
section: authoring
---

- **A fact missing on one side of a comparison is no longer ambiguous** (#PR). `api/v0`'s `contract` facts now declare `since`, the fluency level that added each one, and `default`, what its absence means, in the published schema ([fluency](docs/contracts/fluency.md)). An extraction can state its `fluency` for each schema and vocabulary it follows, and list the facts it didn't record in `unrecorded`, for the run or for one item. A fact only one side knows is no change at its default; with another value, the change is `modified` and lists it in its new `unrecorded`, marked `unrecordedOnly` when it's the only difference. An extraction without `fluency`, such as any written by an earlier release, reads as level 1, where a fact added later is known only where an item writes it, so a base from before a fact was added no longer shows a change in it. Nothing writes `fluency` yet; the SDKs and built-ins follow.
