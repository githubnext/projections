# How the runner finds a command's program

A command's argv runs without a shell. This page covers how the runner finds the
program it names: a bare `python3` or `python`, any other name with or without
`--trust`, Windows' extensions and batch files, `projections doctor`, and
commands in a container. The rest of a command's process, its environment and
its limits, is in the [extractor contract](../contracts/extractors.md#process).

When a command starts with the bare program name `python3` or `python`, the
runner resolves this machine's Python 3 regardless of how the launcher is named:
it tries the name as written, then the other name, and finally the Windows
`py -3` launcher, running the first one that reports Python 3. That way
`["python3", "extract.py"]` works on macOS, Linux, and Windows machines that
only have `python` or `py`, while skipping a `python` that points to Python 2.
Any other program is found on `PATH` by the run's trust. Under `--trust`, where
the repository already runs its own code (custom commands, `prepare` steps,
renderer builds), it is the plain `PATH` search, so an activated `.venv/bin` or
`node_modules/.bin` in the repository is found, by its absolute path, but never
in a relative or empty `PATH` entry. Without `--trust` (built-ins,
`projections doctor`, the runner's own `git` and container engine), a name
without a directory is found on every platform outside relative `PATH`
directories, the examined repository (with every other checkout of it: the main
one, each linked worktree and any checkout whose own `.git` leads to the
repository's Git directory, though nothing there records it), the revision's
workspace and the command's directory, by its absolute path, or the command
doesn't start. When it isn't found, the failure says so, and that relative
directories were skipped when `PATH` has any. On Windows a bare name such as
`npm` is found either way with `.com`, `.exe`, `.bat` and `.cmd` in that order.
A bare `python3` or `python`'s interpreter is found the same way; `doctor` asks
it, and `go` and `dotnet`, its version from a fresh directory of its own in the
temporary directory, with a `PATH` without relative directories or the
repository's, and never runs a batch file. When no directory is left, a probe,
or a program a bridge starts for a built-in, gets `/dev/null` as its `PATH` on
Unix (empty on Windows, which then searches nothing), never an empty `PATH`,
which Unix reads as the directory it runs in. `doctor` decides whether a name is
a path or is found on `PATH` as the extraction does: by the platform's
separators, and on Windows a drive or a stream. For a command that runs under
`--trust`, `doctor` reports the program that run would find, the repository's
own included, but starts only one outside the repository: an interpreter in an
activated `.venv` counts as found, unverified. A batch file runs through Rust's
spawning, which escapes each argument for `cmd.exe`, with
`NoDefaultCurrentDirectoryInExePath` set and relative directories (and without
trust, the repository's) left off its `PATH`. Under `--trust`, an explicit path
like `.venv/bin/python` runs as written. Without `--trust`, an explicit path
runs only when the file it names, from the directory the command runs in, is
outside the same directories: the examined repository with its Git directory and
every checkout of it, the revision's workspace, the command's directory, the
checkout each of those is in, and the directory Projections itself runs in with
its checkout, when that is in a checkout. The file is the one the system opens:
the path's directory resolved as the system resolves it, links before `..`, so
`link/../tool` is the `tool` beside where `link` leads, with its own name kept.
That file must be outside them with its links resolved, and so must the path as
it is written, its `.` and `..` steps taken from its text, without regard to
case on Windows. It then runs by that file's absolute path. A path inside them
is refused, however it reaches there (relative, absolute, through `..` or
through a link), with a failure that says it is inside the repository, and
`doctor` reports it as missing for the same reason. The runner's own executable,
which runs the built-in extractors, is the exception. Commands inside a
container (`--isolation container`) always run as written.

The repository is kept out by its directories, not by what other directories
hold. A directory on `PATH` outside it may still hold an entry point you
installed from it: a link `npm link` or you made, an editable install
(`pip install -e`), or a program built from it (`cargo install --path`). That is
your machine's setup, and a program started without `--trust` runs it by name
like any other installed program. `projections doctor` warns of each link on
`PATH` into the repository; it can't tell the others from any other program.

An extractor on the Rust SDK finds the Git it reads the revision with by the
same rules, from the SDK's `programs` module, which the runner's search is:
never in a relative or empty `PATH` entry, the Git directory, the directory it
runs in or the checkout each of those is in, by its absolute path, and on
Windows only as `git.exe`.

So does a tool a Rust SDK extractor runs by a bare name (`cx.tool("node")`): it
is found on the `PATH` it runs with, never in a relative directory, and without
`--trust` never in the examined repository, the directory it runs in, the
extractor's own directory (in a checkout or not, such as a copy of the
repository's files when its program comes from another revision) or the checkout
each is in, and on Windows only as an `.exe`. A tool whose environment has no
`PATH` at all is found on the runner's own `PATH`, by the same rules; an empty
`PATH` finds nothing. A tool it names by a path (`cx.tool("bin/tool")`) runs as
written under `--trust`, and without it only outside those same directories, by
the absolute path it names from where the tool runs, as the runner's own
commands do. On Windows a batch file named that way runs as one found on `PATH`
does, with `NoDefaultCurrentDirectoryInExePath` set and a `PATH` without
relative directories or those it is kept out of.

The interpreter a built-in starts its program with (Python, Ruby, PHP or
`dotnet`), and the Python `projections doctor` asks for a built-in's
`inputs.python`, is found by one rule for every name, versioned (`python3.12`)
or not: the first file of that name in an absolute `PATH` directory, on Windows
the name with `.exe`, that can run and isn't in the examined repository, any of
its checkouts or its Git directory.
