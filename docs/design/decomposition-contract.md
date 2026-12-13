# Decomposition contract

Status: **proposed**. This contract generalizes the
[`go-request-flows` pilot](../../packages/extractors/sdk-go/requestflows/README.md).
Only the Go API exists today; the other signatures below describe the intended
public API, not packages available to install yet.

## Questions for the owner

- Should the shared Rust crate and the .NET and Python packages be published
  under the names proposed below? Their release and compatibility policy needs
  an owner before the first built-in depends on them.
- Should an extension that intentionally replaces or removes a default pass be
  held to preservation conformance, or use a separate, explicitly documented
  compatibility test? This proposal reserves preservation for additive
  extensions.
- Which renderer-specific invariants, beyond preserving the input and stable
  model identities, belong in a common renderer harness? Visual and
  accessibility checks remain renderer-specific.

## Common model

An **analysis** is a typed view of a subject, including reusable **facts** about
its syntax, symbols and references. `Analyze` loads it once per run. Facts
expose enough information to express conventions without reparsing. They are
read-only unless a built-in explicitly documents a mutation; as in the Go pilot,
an analysis that passes mutate serves only one run. Repeat analysis for a second
run.

A named **pass** consumes a shared **flow** and either succeeds or fails. The
flow carries the analysis, options, graph, entry points and metadata, plus
built-in-specific state. `Default(options)` returns the ordered built-in passes.
`Before`, `After`, `Replace`, and `Without` produce a new composition; they
never modify the original. A missing target fails with the target and available
pass names, no later than execution. Pass names are stable extension points.
Duplicated names must be rejected, so a target is unambiguous. Run passes in
order and stop at the first failure, identifying the failing pass; do not return
a partial extraction as success. The Go pilot currently finds the first matching
name; rejecting duplicates is a proposed tightening for new implementations, not
a claim about the existing API.

An **entry** is a named starting point and the steps it runs. A pass adds it
before the pass that reaches it; a late addition is an error. A **graph**
accumulates entities and relationships. Typed `Node<T>` and `Edge<T>` carry
JSON-object data (or no data), not untyped serialized strings. Edges name their
kind and endpoints; their ID is `kind:from->to`, as in the pilot. Items are kept
once by ID, first writer wins; callers must not depend on accidental collisions.
Output sorts entities and relationships by ID and preserves meaningful ordered
arrays. Equal input, options, library version and pass composition must produce
the same extraction; avoid clocks, randomness, machine paths and unspecified map
or filesystem iteration order.

An extension uses a namespace of its own for added entity IDs:
`<namespace>:<nonempty-key>`. Namespaces match `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`.
Each built-in publishes its reserved prefixes; extension APIs reject those
prefixes and invalid or empty keys. The Go pilot reserves `route`, `routes`,
`func`, `package`, `sink`, `flag` and `boundary`. Distinct conventions
coordinate their own prefixes. Built-in passes may use their reserved IDs. An
extension does not alter the IDs or schema of the items it shares with the
built-in.

Analysis, composition and serialization errors are surfaced with context;
invalid data, missing passes and invalid namespaces never become empty,
successful output. Absent subject and failed analysis are distinct, following
the [extractor contract](../contracts/extractors.md). Custom extensions run
under its trust and cache rules: declare their source and pinned dependencies in
the extractor definition, and require `--trust` when executing repository code.

## Conformance

Each public library supplies a harness that runs a fresh default analysis and
composition, then a fresh additive extension twice on the same fixture. It
normalizes and validates each extraction, checks unique IDs and that every
relationship endpoint exists, and compares repeated extension output for
determinism. Every default item must remain unchanged, including its kind,
label, evidence, data, confidence, previous IDs and relationship endpoints. A
built-in may document narrowly scoped, justified exceptions: the pilot allows a
function's role and folds to change when a new entry makes it independently
reachable. The harness returns both extractions and added IDs for the caller's
own assertions. Tests should assert the house convention's behavior, not just
invoke the harness.

`Replace` and `Without` are supported composition operations, but their
intentional changes may not pass the additive preservation check. Their authors
must test and document the resulting compatibility separately; the harness must
not silently waive missing or changed items.

## Shared versus language-specific

The extraction schema and host normalization are the shared authority for wire
format, item identity, uniqueness and well-formedness; use the existing SDK
protocol and host validation instead of defining another format. The host cannot
enforce a pass's namespace ownership or detect a nondeterministic run from one
output. Each language's public composition library therefore checks namespaces
and pass operations locally, and its harness repeats and compares extractions.
Family-specific loaders, facts, built-in reserved prefixes and pass
implementations live beside their family. Keep the compatibility tests and
examples aligned with this contract, rather than porting an entire parser or
host into every language.

## Family APIs

Signatures below omit family-specific options, fact fields and error context for
brevity. Names, package locations and packaging are proposals; each library
documents concrete facts, entry steps, reserved prefixes and its default pass
names. Examples are sketches of extension code, not runnable until those
libraries ship.

### Rust-native readers

Publish `projections-decomposition` from `packages/extractors/decomposition` for
common `Pass`, `Passes`, `Flow`, `Graph`, `Node<T>`, `Edge<T>` and conformance
support. Each reader publishes its own typed library crate alongside its thin
built-in entry. Prefer the existing extractor SDK's extraction types.

```rust
fn analyze(subject: &Subject, options: &Options) -> Result<Analysis>;
fn default(options: &Options) -> Passes<Analysis>;
fn run(analysis: Analysis, options: &Options, passes: Passes<Analysis>) -> Result<Extraction>;
// Pass<Analysis>::new(name, |flow: &mut Flow<Analysis>| -> Result<()> { ... })
// passes.before(name, pass), .after(name, pass), .replace(name, pass), .without(name)
```

A team adds the published reader crate and decomposition crate to its
`Cargo.toml`, builds a custom extractor binary, and declares that command and
its sources in its projection. For example, a `classifyWidgets` pass reads typed
registration facts and adds `widget:<key>` entries before reach:

```rust
let passes = reader::default(&options).before(reader::PASS_REACH, classify_widgets())?;
reader::main(passes)
```

### TypeScript / Node helpers

Export common types and runtime from `@githubnext/projections-sdk/decomposition`
and its harness from `@githubnext/projections-sdk/decomposition/testing`; family
loaders and built-in passes are separate typed exports of the SDK. Keep
Node-only loader code out of browser renderer entry points.

```ts
interface Pass<A> { readonly name: string; run(flow: Flow<A>): void | Promise<void> }
class Passes<A> {
  before(name: string, ...add: Pass<A>[]): Passes<A>
  after(name: string, ...add: Pass<A>[]): Passes<A>
  replace(name: string, pass: Pass<A>): Passes<A>
  without(name: string): Passes<A>
}
function analyze(subject: Subject, options: Options): Promise<Analysis>
function defaults(options: Options): Passes<Analysis>
function run(analysis: Analysis, options: Options, passes: Passes<Analysis>): Promise<Extraction>
```

`Flow<A>` owns `analysis`, `graph`, entries and metadata; `Graph` accepts
`Node<T>` and `Edge<T>` with JSON-object data. `compose` in the testing export
accepts fresh-run callbacks and returns the default and extended extractions and
added IDs, throwing assertion errors on conformance failures. A team installs
the SDK, compiles its custom extractor and declares its command and sources. A
`classifyWidgets` pass reads typed facts and adds entry points before reach:

```ts
await main(options => defaults(options).before(PASS_REACH, classifyWidgets()))
```

### .NET helpers

Publish a NuGet package `GitHubNext.Projections.Decomposition` under
`packages/extractors/sdk-dotnet`, and a separate public family library for
loader and passes. The project runner remains a thin Rust entry.

```csharp
Task<Analysis> AnalyzeAsync(Subject subject, Options options);
Passes<Analysis> Default(Options options);
Task<Extraction> RunAsync(Analysis analysis, Options options, Passes<Analysis> passes);
// Pass<TAnalysis>(string Name, Func<Flow<TAnalysis>, Task> Run)
// passes.Before(name, pass), After, Replace, Without
```

A team references the NuGet libraries in its project, builds a console extractor
and declares `dotnet run --project ...` and its sources. A `ClassifyWidgets`
pass reads registrations and adds widget entries before reach:

```csharp
await Reader.MainAsync(options => Reader.Default(options).Before(Reader.PassReach, ClassifyWidgets()));
```

### Python helpers

Publish `projections-decomposition` from `packages/extractors/sdk-python`, with
typed family libraries installed into the same environment as the custom
extractor. The Python protocol SDK supplies the extraction representation.

```python
def analyze(subject: Subject, options: Options) -> Analysis: ...
def default(options: Options) -> Passes[Analysis]: ...
def run(analysis: Analysis, options: Options, passes: Passes[Analysis]) -> Extraction: ...
# Pass(name: str, run: Callable[[Flow[A]], None])
# passes.before(name, pass_), .after(...), .replace(...), .without(...)
```

A team installs the pinned libraries in its Python environment and declares its
script and sources as a custom extractor. A `classify_widgets` pass uses typed
facts to add entries before reach:

```python
main(lambda options: default(options).before(PASS_REACH, classify_widgets()))
```

### Renderers

Renderer models and layout passes are browser-safe public exports of
`@githubnext/projections-sdk`, with each renderer's model in its own subpath.
They compose on the public renderer kit, not the Node extractor loader. A
renderer flow carries the immutable input document and typed view model rather
than pretending that a view is an extraction; where a renderer uses a graph, its
typed nodes, edges and stable IDs follow the same ownership and determinism
principles.

```ts
function analyze(document: Document, options: Options): Analysis
function defaults(options: Options): Passes<Analysis>
function renderModel(analysis: Analysis, options: Options, passes: Passes<Analysis>): Promise<ViewModel>
```

A team installs the SDK, builds its renderer with the public Vite integration,
and declares the resulting renderer in its projection. An `annotateWidgets` pass
reads the model and adds its own widget annotations before layout:

```ts
const model = await renderModel(analyze(document, options), options,
  defaults(options).before(PASS_LAYOUT, annotateWidgets()))
```

The renderer harness checks deterministic models, preserved input and stable
identities and returns the model for assertions. Renderer-specific tests cover
layout, accessibility and display of changed fields; it does not claim that
extractor entity preservation is a sufficient visual correctness test.
