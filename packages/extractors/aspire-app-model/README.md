---
description: "An Aspire AppHost's resources, references and waits, read from its C# source (architecture/v0)"
---

# Aspire app model — `architecture/v0`

The app model an [Aspire](https://aspire.dev) AppHost declares, read from its C#
source: each resource its `builder.Add*("name")` calls add, and the
`WithReference`, `WaitFor` and parent links between them. It runs nothing (no
.NET SDK, no build, no containers), so any revision of any repository with an
AppHost can be read.

The user-facing page is
[`docs/builtins/extractors/aspire-app-model.md`](../../../docs/builtins/extractors/aspire-app-model.md).
It is drawn by the `architecture` presentation of the
[graph renderer](../../renderers/graph/README.md), which draws an `app-host`
entity as a boundary around its resources.

## Inputs

| Input     | Meaning                                                                                            |
| --------- | -------------------------------------------------------------------------------------------------- |
| `include` | Globs selecting the `.cs` files to read; default every `.cs` file                                  |
| `exclude` | Globs to skip, for example `["samples/**"]`; `bin` and `obj` directories (build output) always are |

No input needs `--trust`. A revision without an AppHost is `absent`.

## How the source is read

There is no C# parser in the repository, and Roslyn would need the .NET SDK, so
the extractor reads the subset of C# AppHosts are written in, tolerantly:

1. **`lexer`** splits the source into identifiers, strings, numbers and
   punctuation. Comments, preprocessor lines and file-based apps' `#:`
   directives are skipped. A string keeps its value when it is constant:
   regular, verbatim, raw, or interpolated without holes.
2. **`parse`** groups tokens into statements and blocks (a block keeps its head:
   `if (…)`, a method's signature, `class C`), recognizes method declarations
   (block- and expression-bodied, extension or not), and reads expressions as
   fluent call chains (`a.B<T>(args).C()`), constant concatenations, `nameof`,
   conditionals and coalescing. Anything else is kept as text and evaluates to
   nothing.
3. **`model`** evaluates the statements in order. The value of
   `DistributedApplication.CreateBuilder(…)` is the builder; an `Add*` call on
   the builder or on a resource whose name argument is a constant string is a
   resource (`kinds.rs` names its kind from the method); variables hold
   builders, resources, constant strings or a resource's endpoint
   (`api.GetEndpoint("https")`). A call to a method the same file declares is
   followed with its parameters bound to the arguments (and defaults), up to 16
   calls deep (a local function also sees its declaring method's locals). A
   resource added more than once (in both branches of an `if`) is one entity.
   Statements under `if`, `else`, `switch` or a loop mark what they add as
   conditional, and so does what follows a `return` under a condition in a
   helper. A value a condition chooses (a variable assigned in a branch,
   `a ? b : c`, a helper's different returns) is every alternative, and a
   reference to it is a conditional relationship to each. A `Main` method runs
   as the entry point; other methods run only when called.
4. **`graph.rs`** writes one `app-host` entity per AppHost directory (labelled
   by its `.csproj`, or its directory for a file-based AppHost) with `contains`
   to each resource, and the `references`, `waits-for` and `parent`
   relationships, each with the calls that make it in `data.via`.

What needs the program to run (a computed name, a call whose receiver or
argument isn't traced to a resource) is recorded in `metadata.unresolved` as
`file:line: message`, and counted in a diagnostic.

Resource IDs are `<AppHost directory>:<name>` (just `<name>` for an AppHost at
the repository's root), since Aspire requires names to be unique within an
AppHost.

## Explore

`projections explore` proposes `aspire-app-model` when an `AppHost.cs`,
`apphost.cs` or `Program.cs` outside tests and examples calls
`DistributedApplication.CreateBuilder` (`declares_app_host`, which the extractor
uses too).

## Tests

`cargo test -p projections-extractor-aspire-app-model` covers the lexer, reader
and evaluator on focused snippets (`src/tests.rs`), and reads a synthetic shop's
AppHost (`tests/fixtures/shop`) before and after a change that adds ordering
through helper extension methods. Its extractions are goldens
(`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them) and the graph renderer's Aspire
scenario. `tests/fixtures/file-based` is a file-based AppHost with `#:project`
directives.
