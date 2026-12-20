---
section: behaviour-changes
---

- **The Rust SDK's positional tool runners are deprecated in favour of `ToolCommand`** (#1516). `execute`, `execute_reporting`, `run` and `Context::run` still work, and run tools exactly as before, but warn: a crate built with `-D warnings` fails until it moves to `cx.tool(program)`. `execute(cx, cwd, argv, stdin, overrides, requires_trust, purpose)` becomes `cx.tool(program).args(args).dir(cwd).stdin(stdin).envs(overrides).purpose(purpose).run()?.stdout`, with `.skip_trust_check()` where `requires_trust` was false; `execute_reporting` ends in `.run_reporting()?.stdout`; `run` ends in `.run_json()`; and `Context::run(cwd, argv, stdin, environment, purpose)` is `.env_clear().envs(environment).skip_trust_check().run_reporting()`. They will be removed in a later release.
