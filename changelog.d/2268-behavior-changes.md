---
section: behavior-changes
---

- **Strict validators need `since` registered to read the domain schemas** (#2268). `api/v0.json`, and `extraction/v0.json`, which applies it, now carry `since`, a keyword of Projections' own on each fact. JSON Schema ignores keywords it doesn't know, but a strict validator such as Ajv, strict by default, rejects them: register it (`new Ajv2020({keywords: ['since']})`). A comparison's change can also carry `unrecorded` and `unrecordedOnly`, which the Engine checks, so a comparator that builds its own changes instead of using the Engine's must write them.
