# Keep an extractor safe

An extractor reads a revision that someone else may have written: a pull
request's head, with its files, its links and its configuration. Projections
keeps that revision from reaching further than the extraction, the run's log and
what the person running it chose to allow
([security architecture](security.md)), but only if every extractor holds up its
end. This page lists what that end is, for an extractor in any language, and the
part of each SDK that does it for you.

The rules hold for custom extractors and built-ins alike. A built-in also
follows [contribute a built-in extractor](contribute-a-built-in-extractor.md),
which adds what its descriptor declares.

In short, an extractor:

1. [Reads the revision only through the SDK](#1-read-the-revision-only-through-the-sdk):
   its own files, within the scope, never through a link.
2. [Runs programs only with trust](#2-run-programs-only-with-trust-from-an-argument-list),
   from an argument list, found outside the repository.
3. [Uses the network only when asked](#3-use-the-network-only-when-its-asked-for),
   and says so.
4. [Gives the same output for the same revision](#4-give-the-same-output-for-the-same-revision).
5. [Shares only what it wrote to be shared](#5-share-only-what-you-wrote-to-be-shared).
6. [Finishes on any input](#6-finish-on-any-input), however large, deep or
   circular.

[In each SDK](#in-each-sdk) maps every rule to the SDK's helper, and says where
an SDK doesn't have one yet.

## 1. Read the revision only through the SDK

Read the revision's files with your SDK's reader (`request.readText` in
TypeScript; [each SDK's](#in-each-sdk) is below), never with the language's own
file API on a path you joined to `root`. The reader reads a file only when:

- **It's one of the revision's own files**: what Git lists for it, plus the
  build outputs the definition declares (`repository.files` and
  `repository.buildOutputs`). A file Git ignores, an installed dependency or
  something a prepare step left on disk isn't one
  ([the extractor contract](../contracts/extractors.md)).
- **It's within the definition's `execution.scope`**, so the cache knows what
  the extraction depends on ([scopes](../runner/execution.md#scopes)).
- **No component of its path is a link**: a symbolic link, a junction or another
  reparse point. Where the platform allows, the reader opens each component
  relative to the directory before it, so a link swapped in after a check is
  refused too
  ([0073](../../.decisions/0073-reads-open-relative-to-each-directory.md)).

Why: a link is a file the revision chooses. `config/settings.json` can be a link
to a file in your home directory, and `docs` can be a link to `/`. Checking the
path's name doesn't help, since the name is inside the scope even when what it
leads to isn't, and checking it with `lstat` before opening it by path leaves a
window in which the path can change. Read through the link, a file from outside
the repository becomes part of an extraction that a pull request comment shows.

Also:

- **List files with the SDK** (`request.files()`), never by walking `root`,
  which holds ignored files too, or with `git ls-files`, which fails in a
  temporary copy.
- **Read under `root`, never relative to the working directory or the
  extractor's own location.** In a comparison those belong to only one of the
  two revisions ([the contract](../contracts/extractors.md)).
- **Write nothing into `root`** except ignored scratch or build directories.
- **Where your runtime can't open a file without following links**, declare the
  operating systems in the definition's `extractor.linkFree`. The runner then
  gives the extractor a copy of the files it may read with no links in it, and
  the SDK reads from it ([link-free copies](../runner/link-free.md),
  [0072](../../.decisions/0072-runner-gives-a-link-free-copy.md)).
- **A path you hand to a program is read by that program**, which follows what
  it follows: a compiler given a project, or `import()` of the project's own
  module. That's running the project's code, which rule 2 covers.

## 2. Run programs only with trust, from an argument list

- **Start a program only in a trusted run.** Reading files needs no trust;
  starting any program does, even one that never runs the repository's code: it
  reads the machine's configuration and credentials and can start other programs
  ([0098](../../.decisions/0098-programs-need-trust-per-input.md),
  [0016](../../.decisions/0016-like-a-test-runner.md)). Every SDK's tool runner
  checks trust before it starts a program unless you opt out, which is only for
  a program that runs no repository code. A built-in declares its programs per
  input, so an input that only reads files needs no trust.
- **Pass an argument list, never a shell command line.** Don't run `sh -c` or
  `cmd /c` with a string you built, and don't split or parse one. Shell text you
  read from the repository, such as a Containerfile's `RUN` lines, is data: read
  it, never run it ([0055](../../.decisions/0055-shell-text-as-data.md)). Every
  SDK's tool runner takes an argument list.
- **Find programs outside the repository.** A program named without a directory
  (`git`, `node`) is found on `PATH`, never in a relative or empty `PATH` entry,
  and, in a run without trust, never in the repository or the directory it runs
  in. Otherwise a revision could add its own `git` and have it run
  ([how the runner finds a command's program](../runner/program-search.md)). The
  Rust SDK does this for every tool and for the `git` it reads Git objects with;
  the [other SDKs don't yet](#gaps).
- **Give a program only the environment the definition grants.** The SDKs' tool
  runners pass the base environment and the definition's
  `execution.environment`: what's needed to find and run programs, never the
  user's profile or secrets unless granted
  ([0032](../../.decisions/0032-extractors-get-the-machine.md),
  [the extractor's environment](../contracts/extractor-environment.md)).
- **Keep child processes attached**, so the runner's timeout stops them with the
  extractor: never detach one (for example with `setsid`)
  ([the process](../contracts/extractors.md#process)).

## 3. Use the network only when it's asked for

- **Reach the network only when `capabilities.network` is true.** It's true only
  when the definition says `"execution": {"network": true}` (or a built-in
  declares a need for its inputs) and the run isn't offline. `--trust` isn't
  network permission ([0040](../../.decisions/0040-no-surprise-network-use.md),
  [network use](../runner/network.md#extractors-and-other-repository-code)).
- **When it's false, run tools in their offline modes**; the runner sets the
  ecosystems' offline variables for you. A step that can't run offline fails,
  saying what to read instead, such as a saved result.
- **Don't download what the project should have installed.** Read the
  dependencies it installed, and when one is missing, fail with a message that
  names it and says to run the projection after the install step.
- **Say so when you do.** An input that contacts a service says so in its
  description, and a fetch is written to stderr before it starts.
- **Treat URLs in the repository as text.** Never fetch, open or resolve one,
  and never render one as a link or a resource reference
  ([the contract](../contracts/extractors.md),
  [0055](../../.decisions/0055-shell-text-as-data.md)).

## 4. Give the same output for the same revision

A comparison shows real changes only when an unchanged revision gives an
unchanged extraction
([deterministic by default](contribute-a-built-in-extractor.md#deterministic-by-default-explicit-when-not)).

- **Read nothing that varies by run**: no clock, random numbers or network
  (outside a declared live mode), and no environment value except those that
  select the toolchain, the installed dependencies or which code to read.
- **Keep the machine out of the output**: no absolute paths, temporary
  directories, user names or host names.
- **Order everything by a stable key.** The SDKs sort items by ID when they
  write the extraction; sort the lists inside an item's data yourself.
- **Name things, not positions.** An ID names the thing itself (`table:orders`),
  never its line number or order in the file
  ([stable IDs](contribute-a-built-in-extractor.md#stable-ids)).
- **Declare what does vary**: `execution.determinism`, `volatile` fields and
  generated values. `projections check` reruns an extraction and names what
  varied.

## 5. Share only what you wrote to be shared

A failure's summary, warnings, limitations and the extraction itself (its IDs,
labels and data) are shared beyond the run's log: in pull request comments, job
summaries and CI artifacts. Only the run's log, stderr, holds everything.

- **Write failures in your own words.** Report one with `fail` and a summary a
  person can act on. A tool's or a library's text, which can quote a credential,
  goes in the first error's `message` or on stderr, never in the summary. Every
  SDK's summary of an error you didn't report says only the SDK's words, unless
  you opt in to sharing your errors' messages; then keeping tool output and
  secrets out of them is yours
  ([0034](../../.decisions/0034-failure-summaries-are-the-sdks-words.md),
  [failures and warnings](../contracts/extractors.md#failures-and-warnings)).
- **Keep a tool's `purpose` a fixed phrase** ("Building the application"): it
  leads the summary.
- **Say where, not what.** A warning or a failure names the file, line and kind
  of problem, never quotes the source or a parser's message that may quote it
  ([0055](../../.decisions/0055-shell-text-as-data.md)).
- **Remove credentials from URLs** before they reach an ID, a label, data, a
  limitation or a diagnostic
  ([0055](../../.decisions/0055-shell-text-as-data.md)).
- **Put no environment value or secret in the extraction.**

## 6. Finish on any input

A revision can hold a file of any size, nesting or shape, written to stop an
extractor rather than describe anything.

- **Bound what you give a parser**: its size and nesting depth. Hostile input
  then gives a skipped item and a warning, never a crash or a hang
  ([0055](../../.decisions/0055-shell-text-as-data.md)). The SDKs' readers stop
  at a size limit, 32 MiB for text.
- **End cycles.** When you follow references from file to file (imports,
  includes, `$ref`), keep a set of what you've visited.
- **Build globs and patterns from repository text with care.** A pattern library
  can fail or take very long on deeply nested input.
- **Fail, never fake.** The runner's timeout and output limits stop an extractor
  that runs away, as a failure. Never recover by writing an empty or partial
  extraction that looks valid
  ([the process](../contracts/extractors.md#process)).

## In each SDK

Each cell names the helper that meets a rule; `—` means the SDK has none yet,
and [gaps](#gaps) says what to do meanwhile. Every SDK reports a failure in your
own words with its `fail`, as the
[SDK consistency table](../contracts/extractors.md#sdk-consistency) lists with
every other shared name.

<!-- prettier-ignore -->
| SDK | Read a revision file | Run a tool, trust checked | Program found outside the repository | Network allowed | Credentials removed from a URL | Parse within bounds |
|---|---|---|---|---|---|---|
| TypeScript | `Request.readText()`, `Request.readBytes()` (Windows: declare `linkFree`) | `Request.run()` | — | — | — | — |
| Python | `Request.read_text()`, `Request.read_bytes()` | `Request.run()` | — | — | — | — |
| Rust | `Context::read_source`, `read_bytes`, `read_json` | `Context::tool` | `programs`, automatic | `Context::network_allowed` | `redaction::url_without_credentials` | `parse_yaml`, `parse_yaml_within`, `runner_globs` |
| Go | `Request.ReadText`, `Request.ReadBytes` | `Request.Run` | — | — | — | — |
| C# | `Request.ReadText()`, `Request.ReadBytes()` | `Request.Run()` | — | — | — | — |
| Java | `Request.readText()`, `Request.readBytes()` (Windows and macOS on Java 17 to 21: declare `linkFree`) | `Request.run()` | — | — | — | — |
| Swift | `Request.readText()`, `Request.readBytes()` (Windows: Git objects only) | `Request.run()` | — | — | — | — |
| Elixir | `Request.read_text!()`, `Request.read_file!()` (every system: declare `linkFree`) | `Request.run()` | — | — | — | — |
| PHP | `Request::readText()`, `Request::readBytes()` (every system but Linux: declare `linkFree`) | `Request::run()` | — | — | — | — |
| Ruby | `Request#read_text`, `Request#read_bytes` (Windows: 64-bit Ruby only) | `Request#run` | — | — | — | — |

What the columns mean:

- **Read a revision file**: the reader rule 1 describes, in every mode the
  runner gives a revision, Git objects included. Rust's free readers
  (`read_source(root, path)`, `read_json`) refuse links below the root they're
  given but don't check the scope or that a file is the revision's: use the
  context's. In parentheses, where the runtime can't open a file relative to its
  directory: there, `linkFree` is the definition's `extractor.linkFree`, naming
  those systems, and without it the SDK refuses to read rather than risk a link.
  TypeScript on Windows refuses a link the revision holds, but not one another
  process swaps in while the file opens. Swift on Windows reads only a revision
  given as Git objects.
- **Run a tool, trust checked**: an argument list, never a shell; the granted
  environment; stdout bounded by `execution.maxOutputBytes`. Trust is checked
  unless you opt out (`requireTrust: false`, `require_trust=False`,
  `skip_trust_check()`, `SkipTrustCheck` and so on).
- **Program found outside the repository**: a bare name is never found in a
  relative `PATH` entry or, without trust, in the repository.
- **Network allowed**: whether `capabilities.network` is true.

### Gaps

Until an SDK has a helper, do what it would:

- **Programs found outside the repository.** Only the Rust SDK skips relative
  `PATH` entries and, without trust, the repository. The others find a bare name
  on `PATH` as the operating system would, and some of them find `git` that way
  when they read Git objects. In a run without trust, start a program by an
  absolute path outside the repository.
- **Network allowed.** Read `capabilities.network` from the request.
- **Credentials in URLs.** Remove the user name and password from a URL before
  it reaches the extraction or a message.
- **Bounded parsing.** Use a parser that takes a depth and size limit, or check
  the input before you parse it.
- **Links on some systems.** Declare `extractor.linkFree` where the table says
  so.

## See also

- [Security architecture](security.md): what Projections guarantees, layer by
  layer
- [The extractor contract](../contracts/extractors.md): the request, the
  process, failures and warnings
- [Network use](../runner/network.md) and
  [how the runner finds a command's program](../runner/program-search.md)
- [Write your first extractor](first-extractor.md) and
  [write an extractor in TypeScript](write-an-extractor.md)
