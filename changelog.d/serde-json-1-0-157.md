---
section: fixes
---

- **The CLI and extractors use serde_json 1.0.157**, which fixes two advisories in the JSON parser: deserializing a `RawValue` from a map skipped validation (RUSTSEC-2026-0649), and crafted input could bypass the nesting limit and overflow the stack (RUSTSEC-2026-0650).
