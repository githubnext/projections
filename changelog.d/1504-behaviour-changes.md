---
section: behaviour-changes
---

- **The Rust SDK's tool runners take a `purpose`, and some built-ins' failure summaries now start with one** (#1504). `Context::run`, `execute`, `execute_reporting` and `run` gain a last argument, `purpose: Option<&str>`: pass `None` to keep a summary as it was. Built-ins that run a tool now say what they were doing when it fails, so their failure summaries start with it, for example `Loading the project's Django models failed: Extractor tool python3 failed: python3 exited with exit code 1`; a check that matches a built-in's summary from its start needs updating. A tool the Rust SDK ran now ends in the words every SDK uses, `npm exited with exit code 1` and `npm was stopped by SIGKILL`, where it said `exit status: 1` and `signal: 9 (SIGKILL)`, in built-ins' summaries and errors too.
