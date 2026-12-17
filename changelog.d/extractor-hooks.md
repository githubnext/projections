---
section: authoring
---

- **CEL hooks for extractors** (#extractor-hooks). The Rust extractor SDK's new `hooks` feature evaluates CEL hooks, the second tier of a built-in's conventions: one expression over one item, type-checked when the definition loads and run under the same cost meter as comparator files. Hooks run on the interpreter `rules.wasm` is built from, linked into the extractor, and can call nothing that reads files, runs programs or reaches the network, so they need no `--trust`. A test holds the native interpreter to the module's results. Built-ins adopt hooks one at a time.
