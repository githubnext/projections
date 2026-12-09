---
section: authoring
---

- **explore proposes every library crate of a Rust workspace** (#PR). It proposed only the 8 crates the most other crates depend on, so in ripgrep it silently dropped grep-printer, the crate 5 of the last 20 changes touched. It now proposes them all, and the sweep, which already extracts only the 5 per extractor whose files the window's changes touched most, picks which run, so sweeps cost the same. Past 50 crates, a safety cap for very large workspaces, explore lists the rest in a new `notProposed` list (in `explore --list --json`, the sweep's JSON and text, `/api/explore` and the agent `explore` tool), each with the reason, instead of dropping them.
