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
  something a prepare step left on disk is one only when the definition declares
  it as a build output ([the extractor contract](../contracts/extractors.md)).
- **It's within the definition's `execution.scope`**, which says what the
  extraction reads ([scopes](../runner/execution.md#scopes)).
- **No component of its path is a link**: a symbolic link, a junction or another
  reparse point. So that a link swapped in after a check is refused too, most
  readers open each component relative to the directory before it
  ([0218](../../.decisions/0218-declared-paths-stay-in-the-repository.md)); a
  few open the file and then check that the path still leads to the file they
  opened; and where the runtime can do neither, the SDK reads from a copy with
  no links in it, or refuses. [In each SDK](#in-each-sdk) says which, and where
  a platform falls short.

Why: a link is a file the revision chooses. `config/settings.json` can be a link
to a file in your home directory, and `docs` can be a link to `/`. Checking the
path's name doesn't help, since the name is inside the scope even when what it
leads to isn't, and checking it with `lstat` before opening it by path leaves a
window in which the path can change. Followed, the link puts a file from outside
the repository into an extraction that a pull request comment shows.

Also:

- **List files with the SDK** (`request.files()`), never by walking `root`,
  which holds ignored files too, or with `git ls-files`, which fails in a
  temporary copy.
- **Read under `root`, never relative to the working directory or the
  extractor's own location.** In a comparison those belong to only one of the
  two revisions ([the contract](../contracts/extractors.md)).
- **Write nothing into `root`** except ignored scratch or build directories.
- **Where your runtime can't open a file without following links**, declare
  those operating systems in the definition's `extractor.linkFree` (a built-in
  declares them in its descriptor). For a revision on disk, the runner then
  gives the extractor a copy of the files it may read with no links in it, which
  an SDK that needs one reads from ([link-free copies](../runner/link-free.md),
  [0218](../../.decisions/0218-declared-paths-stay-in-the-repository.md)).
- **A path you hand to a program is read by that program**, which follows what
  it follows: a compiler given a project, or `import()` of the project's own
  module. That's running the project's code, which rule 2 covers.

## 2. Run programs only with trust, from an argument list

- **Start a program only in a trusted run.** Reading files needs no trust;
  starting any program does, even one that never runs the repository's code: it
  reads the machine's configuration and credentials and can start other programs
  ([0204](../../.decisions/0204-projections-run-like-a-test-runner.md)). Every
  SDK's tool runner checks trust by default before it starts a program: leave
  that check on, though each SDK lets you turn it off. (An SDK's own reads of
  Git objects start `git` without trust.) A built-in declares its programs per
  input, so an input that only reads files needs no trust.
- **Pass an argument list, never shell text you built.** Don't run `sh -c` or
  `cmd /c` with a string you put together, and don't split or parse one. Shell
  text you read from the repository, such as a Containerfile's `RUN` lines, is
  data: read it, never run it
  ([0217](../../.decisions/0217-shell-strings-are-never-parsed.md)). Every SDK's
  tool runner takes an argument list.
- **Find programs outside the repository.** A program named without a directory
  (`git`, `node`) is found on `PATH`, never in a relative or empty `PATH` entry,
  and, in a run without trust, never in the repository or the directory it runs
  in. Otherwise a revision could add its own `git` and have it run
  ([how the runner finds a command's program](../runner/program-search.md)). The
  Rust SDK does this for a tool named without a directory and for the `git` it
  reads Git objects with; the [other SDKs don't yet](#gaps).
- **Give a program only the environment the definition grants.** The SDKs' tool
  runners pass the base environment and the definition's
  `execution.environment`: what's needed to find and run programs, never the
  user's profile or secrets unless granted
  ([0215](../../.decisions/0215-extractors-get-the-machine-not-the-user.md),
  [the extractor's environment](../contracts/extractor-environment.md)). The
  variables you add to a run are yours: add none the definition doesn't grant.
- **Keep child processes attached**, so the runner's timeout stops them with the
  extractor: never detach one (for example with `setsid`)
  ([the process](../contracts/extractors.md#process)).

## 3. Use the network only when it's asked for

- **Reach the network only when `capabilities.network` is true.** It's true only
  when the definition says `"execution": {"network": true}` (or a built-in
  declares a need for its inputs) and the run isn't offline. `--trust` isn't
  network permission ([0214](../../.decisions/0214-network-never-a-surprise.md),
  [network use](../runner/network.md#extractors-and-other-repository-code)).
- **When it's false, reach nothing**: run tools in their offline modes yourself.
  It can be false in an online run as well as an offline one, and the
  ecosystems' offline variables the runner sets in an offline run are best
  effort, since a tool that reads none of them still reaches the network. A step
  that can't run offline fails, saying what to read instead, such as a saved
  result.
- **Don't download what the project should have installed.** Read the
  dependencies it installed, and when one is missing, fail with a message that
  names it and says to run the projection after the install step.
- **Say so when you do.** An input that contacts a service says so in its
  description, and the extractor writes a line to stderr before each fetch
  starts: the CLI announces only the accesses it makes itself.
- **Treat URLs in the repository as text.** Never fetch, open or resolve one,
  and never render one as a link or a resource reference
  ([the contract](../contracts/extractors.md),
  [0217](../../.decisions/0217-shell-strings-are-never-parsed.md)).

## 4. Give the same output for the same revision

A comparison shows real changes only when an unchanged revision gives an
unchanged extraction
([deterministic by default](contribute-a-built-in-extractor.md#deterministic-by-default-explicit-when-not)).

- **Read nothing that varies by run**: no clock, random numbers or network
  (outside a declared live mode), and no environment value except those that
  select the toolchain, the installed dependencies or which code to read.
- **Keep the machine out of the output**: no absolute paths, temporary
  directories, user names or host names.
- **Order everything by a stable key.** Items are sorted by ID for you, by the
  Engine as it reads the extraction; sort the lists inside an item's data
  yourself.
- **Name things, not positions.** An ID names the thing itself (`table:orders`),
  never its line number or order in the file
  ([stable IDs](contribute-a-built-in-extractor.md#stable-ids)).
- **Declare what does vary**: `execution.determinism`, `volatile` fields and
  generated values. `projections check` reruns an extraction that isn't
  `observed` to check its determinism, and names what varied.

## 5. Share only what you wrote to be shared

A failure's summary, warnings, limitations and the extraction itself (its IDs,
labels and data) are shared beyond the run's log: in pull request comments, job
summaries and CI artifacts. Details belong in the run's log, stderr.

- **Write failures in your own words.** Report one with `fail` and a summary a
  person can act on. A tool's or a library's text, which can quote a credential,
  goes in the first error's `message` or on stderr, never in the summary. Every
  SDK's summary of an error you didn't report says only the SDK's words, unless
  you opt in to sharing your errors' messages; then keeping tool output and
  secrets out of them is yours
  ([0216](../../.decisions/0216-shared-summaries-hold-authored-words.md),
  [failures and warnings](../contracts/extractors.md#failures-and-warnings)).
- **Keep a tool's `purpose` a fixed phrase** ("Building the application"): when
  the SDK reports that tool's failure, the purpose leads it.
- **Say where, not what.** A warning or a failure names the file, line and kind
  of problem, never quotes the source or a parser's message that may quote it
  ([0217](../../.decisions/0217-shell-strings-are-never-parsed.md)).
- **Remove credentials from URLs** before they reach an ID, a label, data, a
  limitation or a diagnostic
  ([0217](../../.decisions/0217-shell-strings-are-never-parsed.md)). The Rust
  SDK's helper removes a URL's password, and an HTTP or HTTPS URL's user name; a
  token in a URL's path or query is yours to leave out.
- **Put no environment value or secret in the extraction.**

## 6. Finish on any input

A revision can hold a file of any size, nesting or shape, written to stop an
extractor rather than describe anything.

- **Bound what you give a parser**: its size, its nesting depth and, for a
  format with references such as YAML's aliases, how far it expands. Hostile
  input then ends in a skipped item with a warning, or a failure that says
  where, never a hang or an exhausted stack
  ([0217](../../.decisions/0217-shell-strings-are-never-parsed.md)). The SDKs'
  text readers read at most 32 MiB by default, which bounds the read, not what a
  parser does with it. Some SDKs' own parsers refuse deep nesting: Java's
  `Json.parse` and Swift's `JSONValue.parse` past 512 levels, PHP's
  `Json::decode` at 4096, and the Rust SDK's `parse_yaml` past 128, with
  `parse_yaml_within` bounding its nodes and bytes too.
- **End cycles.** When you follow references from file to file (imports,
  includes, `$ref`), keep a set of what you've visited.
- **Build globs and patterns from repository text with care.** A pattern library
  can fail or take very long on deeply nested input; the Rust SDK's
  `runner_globs` refuses a glob that nests too deep.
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
| SDK | Read a revision file | Run a tool, trust checked | Program found outside the repository | A network helper | Credentials removed from a URL |
|---|---|---|---|---|---|
| TypeScript | `Request.readText()`, `Request.readBytes()` (on disk on Windows: declare `linkFree`) | `Request.run()` | — | — | — |
| Python | `Request.read_text()`, `Request.read_bytes()` | `Request.run()` | — | — | — |
| Rust | `Context::read_source`, `read_bytes`, `read_json` | `Context::tool(…).run()` | Automatic | `Context::network_allowed` | `redaction::url_without_credentials` |
| Go | `Request.ReadText`, `Request.ReadBytes` (opens, then checks) | `Request.Run` | — | — | — |
| C# | `Request.ReadText()`, `Request.ReadBytes()` | `Request.Run()` | — | — | — |
| Java | `Request.readText()`, `Request.readBytes()` (on disk on Windows and macOS with Java 17 to 21, and on 32-bit Windows: declare `linkFree`) | `Request.run()` | — | — | — |
| Swift | `Request.readText()`, `Request.readBytes()` (on disk on Windows: refused) | `Request.run()` | — | — | — |
| Elixir | `Request.read_text!()`, `Request.read_file!()` (on disk: declare `linkFree`) | `Request.run()` | — | — | — |
| PHP | `Request::readText()`, `Request::readBytes()` (opens, then checks, on Linux; on disk elsewhere: declare `linkFree`) | `Request::run()` | — | — | — |
| Ruby | `Request#read_text`, `Request#read_bytes` (on disk on Windows: 64-bit Ruby) | `Request#run` | — | — | — |

What the columns mean:

- **Read a revision file**: the reader rule 1 describes, in every mode the
  runner gives a revision, Git objects included. Without a note, it refuses a
  link at any component as it opens the file, on every platform. "Opens, then
  checks" means it opens the file and then checks that the path, through
  directories alone, still leads to the file it opened. "Declare `linkFree`"
  means naming those systems in the definition's `extractor.linkFree`; without
  it the SDK refuses to read there, except TypeScript on Windows, which refuses
  a link the revision holds but can't catch one another process swaps in while
  the file opens. Rust's free readers (`read_source(root, path)`, `read_json`)
  refuse links below the root they're given but don't check the scope or that a
  file is the revision's: use the context's.
- **Run a tool, trust checked**: an argument list, never a command line you
  wrote; the base environment and the definition's grants; stdout bounded by
  `execution.maxOutputBytes`; and trust checked first.
- **Program found outside the repository**: a bare name is never found in a
  relative `PATH` entry or, without trust, in the repository, and neither is the
  `git` the SDK reads Git objects with.
- **A network helper**: one that says whether `capabilities.network` is true.

### Gaps

These are where the SDKs don't yet do what this page asks. Until one does:

- **Programs found outside the repository.** Only the Rust SDK skips relative
  `PATH` entries and, without trust, the repository. The others search `PATH`
  much as the operating system would, and most of them start `git` by its bare
  name when they read Git objects. So keep relative entries, such as `.`, off
  the `PATH` an extractor runs with, and, for a run without trust, every
  directory in the repository or its workspaces, an activated `.venv/bin` or
  `node_modules/.bin` included, whether named directly or through a link. On
  Windows, the system can also find a bare name in the directory a program
  starts in, so start a run without trust outside the repository.
- **A checkout nothing names.** The Rust SDK keeps out every checkout Git
  records under the repository's Git directory, and any whose own `.git` leads
  there. It misses a checkout with no `.git` of its own that only a
  `core.worktree` in a file the config includes names (`include.path`,
  `includeIf`), since it doesn't read included files. Keep such a checkout's
  directories off the `PATH` of a run without trust.
- **Entry points you installed from the repository.** A program started without
  trust never searches the repository, but a directory on `PATH` outside it can
  hold a link into it (`npm link`'s, or one you made), an editable install
  (`pip install -e`) or a program built from it (`cargo install --path`). These
  are your machine's setup, and run by name like any other installed program.
  `projections doctor` lists the links.
- **A network helper.** Read `capabilities.network` from the request.
- **Credentials in URLs.** Remove the user name and password from a URL before
  it reaches the extraction or a message.
- **Bounded parsing.** Use a parser that takes a depth and size limit, or check
  the input before you parse it.
- **Swift on Windows.** The Swift SDK reads a revision on disk nowhere on
  Windows and doesn't read a `linkFree` copy, and the runner gives only
  built-ins a revision as Git objects, so a custom Swift extractor can't read
  the revision on Windows yet.

## See also

- [Security architecture](security.md): what Projections guarantees, layer by
  layer
- [The extractor contract](../contracts/extractors.md): the request, the
  process, failures and warnings
- [Network use](../runner/network.md) and
  [how the runner finds a command's program](../runner/program-search.md)
- [Write your first extractor](first-extractor.md) and
  [write an extractor in TypeScript](write-an-extractor.md)
