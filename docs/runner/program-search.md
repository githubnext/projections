# How the runner finds a command's program

A command's argv runs without a shell. This page covers how the runner finds the
program it names: a bare `python3` or `python`, any other name, Windows'
extensions and batch files, `projections doctor`, and commands in a container.
The rest of a command's process, its environment and its limits, is in the
[extractor contract](../contracts/extractors.md#process).

When a command starts with the bare program name `python3` or `python`, the
runner resolves this machine's Python 3 regardless of how the launcher is named:
it tries the name as written, then the other name, and finally the Windows
`py -3` launcher, running the first one that reports Python 3. That way
`["python3", "extract.py"]` works on macOS, Linux, and Windows machines that
only have `python` or `py`, while skipping a `python` that points to Python 2.
Each launcher is asked its version where the command runs, so a version manager
selects the project's Python as it will for the command.

Any other name without a directory is found on `PATH` as your shell finds it: in
the order `PATH` lists its directories, an activated `.venv/bin` or
`node_modules/.bin` in the repository included, and started by its absolute
path. A relative or empty `PATH` entry is never searched, since it would be read
from wherever the process runs. When the program isn't found, the failure says
so, and that relative directories were skipped when `PATH` has any. On Windows a
bare name such as `npm` is found with `.com`, `.exe`, `.bat` and `.cmd` in that
order, whatever `PATHEXT` says; the runner's own programs (its `git`, the GitHub
CLI and a container engine) are found only as their `.exe`. A path such as
`.venv/bin/python` runs as written, from the directory the command runs in.

A batch file runs through Rust's spawning, which escapes each argument for
`cmd.exe`, with `NoDefaultCurrentDirectoryInExePath` set and relative
directories left off its `PATH`. When no directory is left, a program a bridge
starts for a built-in gets `/dev/null` as its `PATH` on Unix (empty on Windows,
which then searches nothing), never an empty `PATH`, which Unix reads as the
directory it runs in.

`projections doctor` looks for each program as the extraction finds it, and
decides whether a name is a path or is found on `PATH` as the extraction does:
by the platform's separators, and on Windows a drive or a stream. It asks a bare
`python3` or `python`'s interpreter its version where the command runs, and `go`
and `dotnet` theirs from a fresh directory of its own in the temporary
directory; it never runs a batch file to ask. Commands inside a container
(`--isolation container`) always run as written.

An extractor on the Rust SDK finds a tool it runs by a bare name
(`cx.tool("node")`), and the Git it reads the revision with, by the same rules,
from the SDK's `programs` module, which the runner's search is: on the `PATH` it
runs with, never in a relative or empty entry, by its absolute path, and on
Windows with the same pinned extensions. A tool whose environment has no `PATH`
at all is found on the runner's own `PATH`, by the same rules; an empty `PATH`
finds nothing. A tool it names by a path (`cx.tool("bin/tool")`) runs as
written.
