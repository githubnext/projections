---
section: behavior-changes
---

- **The Ruby extractor SDK writes exact numbers** (#2254). `Request#write` now writes a number past JavaScript's safe-integer range in an item's `data` or the `metadata` as an exact number, `{"exactNumber": "9223372036854775807"}`, where the runner refused the bare number before, and escapes a real object that looks like one with `~` (a literal `{"exactNumber": "12"}` is written `{"~exactNumber": "12"}`), as the other SDKs do. `Generations` reads a replayed value's exact numbers back as numbers. An extractor that wrote the form itself now writes it escaped: hold the number instead ([exact numbers](docs/contracts/extractions.md#exact-numbers)).
