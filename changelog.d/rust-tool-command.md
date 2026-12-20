---
section: authoring
---

- **The Rust SDK runs a tool with a builder, `cx.tool(program)`**, as the other SDKs name their options: `cx.tool("npm").args(["ls", "--json"]).purpose("Reading the project's packages").run()?`. A `ToolCommand` sets the working directory (`dir`), `stdin`, variables over the granted environment (`env`, `envs`, or exactly those with `env_clear`), a lower stdout bound (`max_stdout`) and `skip_trust_check` for a tool that runs no repository code, and runs with `run`, `run_reporting` (without the generic installation advice) or `run_json`. It runs the argument list without a shell, after checking trust, with the same environment, output bounds and `purpose` rules as before. Every built-in now uses it; their extractions and failure summaries are unchanged.
