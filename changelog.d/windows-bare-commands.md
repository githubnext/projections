---
section: fixes
---

- **On Windows, a definition runs a `.cmd` or `.bat` program by its bare name, such as `elixir`, `npm` and `npx`** (#PR). An extractor command or a `prepare` step that named a bare program found it only as an `.exe`, so `["elixir", "extract.exs"]` or `["npm", "ci"]` failed on Windows unless the definition named `elixir.bat` or `npm.cmd`. The runner now finds a bare name on the command's `PATH` with its extension, trying `.com`, `.exe`, `.bat` and `.cmd` in that order, never in the repository or the directory the command runs in, and Rust escapes a batch file's arguments for `cmd.exe`. A name with a directory or an extension runs as written, as before.
