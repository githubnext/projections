# Extractor SDKs

How the extractor SDKs stay alike: the names each gives the concepts of
[the extractor contract](extractors.md), and the conformance suite that holds
every SDK to it.

## SDK consistency

Projections has an extractor SDK per language: TypeScript
(`@githubnext/projections-sdk/extractor`), Python (`githubnext-projections`, the
`projections` module, which the runner also bundles), Rust
(`projections-extractor-sdk`), Go (`packages/extractors/sdk-go`), C#
(`GitHubNext.Projections.Extractor`) and Java
(`com.githubnext.projections:projections-extractor`), and expects more. They
differ only where a language's idioms require it, so an extractor reads the same
in each. Names follow TypeScript's, in each language's case: Python and Rust use
snake_case, Go's exported names and C#'s are capitalized, and Java's are methods
in camelCase with constants in `UPPER_SNAKE_CASE`. Messages use the same words,
the SDK contract's shared messages, and every SDK runs the same cases
([conformance](#conformance)). Each adds the inputs it records as missing to
those an extractor gives, as one set in byte order, and leaves a `missingInputs`
that isn't an array of strings for the runner to report.

Swift's is the SwiftPM package `projections-swift`, with the library
`ProjectionsExtractor` (`packages/extractors/sdk-swift`). Its
`projections init --language swift` starter is a SwiftPM package that depends on
it: on the copy the CLI bundles, which the runner names in
`PROJECTIONS_SWIFT_SDK`, until the SDK's mirror repository publishes it
([interim bundling](../builtins/README.md#interim-bundling)).

Each shared concept has a name in every SDK. A `—` cell is a deliberate gap and
says why. This table is also the checklist for a new SDK, and
`packages/cli/test/extractor-sdks.test.mjs` fails when an SDK doesn't declare a
name the table gives it, a cell is empty, or an SDK column has no sources to
check. `tools/sdkgen` generates it, with each SDK's shared constants and
messages, from the SDK contract
([`contract.json`](../../packages/schemas/fixtures/sdk/contract.json), written
from `packages/schemas/src/sdk.ts`), so edit the contract rather than the table:

<!-- generated: sdk-concepts -->
<!-- prettier-ignore -->
| Concept | TypeScript | Python | Rust | Go | C# | Java | Swift | Elixir | PHP | Ruby |
|---|---|---|---|---|---|---|---|---|---|---|
| Read the request | `readRequest()`, `request` | `read_request()`, `request` | `Context::read` | `ReadRequest` | `Request.ReadStdin()`, `Request.Read()` | `Request.readStdin()`, `Request.read()` | `Request.readStandardInput()` | `Request.read_stdin!()`, `Request.read!()` | `Request::readStdin()`, `Request::read()` | `Request.read`, `Request.parse` |
| The project's directory | `Request.root` | `Request.root` | `Context::root` | `Request.Root` | `Request.Root` | `Request.root()` | `Request.root` | `Request.root()` | `Request::root()` | `Request#root` |
| The repository's root | `Request.repositoryRoot` | `Request.repository_root` | `Context::repository_root` | `Request.RepositoryRoot` | `Request.RepositoryRoot` | `Request.repositoryRoot()` | `Request.repositoryRoot` | `Request.repository_root()` | `Request::repositoryRoot()` | `Request#repository_root` |
| The project | `Request.project` | `Request.project` | `Context::project` | `Request.Project` | `Request.Project` | `Request.project()` | `Request.project` | `Request.project()` | `Request::project()` | `Request#project` |
| The revision's files | `Request.files()` | `Request.files()` | `Context::files` | `Request.Files` | `Request.Files()` | `Request.files()` | `Request.files()` | `Request.files()` | `Request::files()` | `Request#files` |
| The definition | `Request.definition` | `Request.definition` | `Context::definition` | `Request.Definition` | `Request.Definition` | `Request.definition()` | `Request.definition` | `Request.definition()` | `Request::definition()` | `Request#definition` |
| Its inputs | `Request.inputs` | `Request.inputs` | `input` | `Request.Inputs`, `Request.DecodeInputs` | `Request.Inputs` | `Request.inputs()` | `Request.inputs` | `Request.inputs()` | `Request::inputs()` | `Request#inputs` |
| Installed dependencies | `Request.checkout` | `Request.checkout` | `Context::checkout` | `Request.Checkout` | `Request.Checkout` | `Request.checkout()` | `Request.checkout` | `Request.checkout()` | `Request::checkout()` | `Request#checkout` |
| The extractor's cache | `Request.cacheDirectory` | `Request.cache_directory` | `Context::cache_directory` | `Request.CacheDirectory` | `Request.CacheDirectory` | `Request.cacheDirectory()` | `Request.cacheDirectory` | `Request.cache_directory()` | `Request::cacheDirectory()` | `Request#cache_directory` |
| Trust | `Request.trusted` | `Request.trusted` | `Context::trusted` | `Request.Trusted` | `Request.Trusted` | `Request.trusted()` | `Request.trusted` | `Request.trusted?()` | `Request::trusted()` | `Request#trusted?` |
| Run a tool, with a purpose | `Request.run()` | `Request.run()` | `Context::tool`, `ToolCommand` | `Request.Run` | `Request.Run()` | `Request.run()`, `ToolCommand` | `Request.run()`, `ToolCommand` | `Request.run()` | `Request::run()` | `Request#run` |
| A subject anchor, a path | `Request.subjectExists()` | `Request.subject_exists()` | `Context::subject_exists` | `Request.SubjectExists` | `Request.SubjectExists()` | `Request.subjectExists()` | `Request.subjectExists()` | `Request.subject_exists?()` | `Request::subjectExists()` | `Request#subject_exists?` |
| A subject anchor, a glob | `Request.subjectMatches()` | `Request.subject_matches()` | `Context::subject_matches` | `Request.SubjectMatches` | `Request.SubjectMatches()` | `Request.subjectMatches()` | `Request.subjectMatches()` | `Request.subject_matches?()` | `Request::subjectMatches()` | `Request#subject_matches?` |
| A path the definition declares | — not yet (#1787) | — not yet (#1787) | `Context::declared_path` | — not yet (#1787) | — not yet (#1787) | — not yet (#1787) | — not yet (#1787) | — not yet (#1787) | — not yet (#1787) | — not yet (#1787) |
| Report the subject's presence | `extraction()` | `extraction()` | `Context::finish` | `Request.Finish` | `Request.Finish()` | `Request.finish()` | `Request.finish()` | `Request.finish()` | `Request::finish()` | `Request#finish` |
| The extraction, checked and sorted | `extraction()` | `extraction()` | `extraction`, `normalize_extraction` | `Extraction`, `Normalize` | `Request.Finish()` | `Request.finish()` | `Request.finish()` | `Request.finish()` | `Request::finish()` | `Request#finish`, `Projections.normalize` |
| Write it, once | `result()` | `result()` | `run` | `Result`, `Write` | `Request.Write()` | `Request.write()` | `Extractor.run()` | `Request.write()` | `Request::write()` | `Request#write` |
| Run the extractor process | — a script reads `request` and calls `result()` | — a script reads `request` and calls `result()` | `run`, `serve` | `Run` | `Extractor.Run()`, `Extractor.RunAsync()` | `Extractor.run()` | `Extractor.run()` | `Extractor.run()` | `Extractor::run()` | `Projections.run` |
| The protocol's version | `PROTOCOL_VERSION` | `PROTOCOL_VERSION` | `PROTOCOL_VERSION` | `ProtocolVersion` | `ProtocolVersion` | `PROTOCOL_VERSION` | `protocolVersion` | `Contract.protocol_version()` | `PROTOCOL_VERSION` | `PROTOCOL_VERSION` |
| The default schema | `DEFAULT_SCHEMA` | `DEFAULT_SCHEMA` | `DEFAULT_SCHEMA` | `DefaultSchema` | `DefaultSchema` | `DEFAULT_SCHEMA` | `defaultSchema` | `Contract.default_schema()` | `DEFAULT_SCHEMA` | `DEFAULT_SCHEMA` |
| A presentation declaration | `Presentation` | `Presentation` | `Presentation` | `Presentation` | `Presentation` | `Presentation` | `Presentation` | `Presentation` | `Presentation` | `Schema::Presentation` |
| A generated value's basis | `basis()` | `basis()` | `Basis` | `NewBasis` | `Basis.Of()` | `Basis.of()` | `Basis` | `Basis.new()` | `Basis::of()` | `Projections.basis` |
| Its digest | `basisDigest()` | `basis_digest()` | `basis_digest` | `BasisDigest` | `Basis.Digest()` | `Basis.digest()` | `Basis.digest` | `Basis.digest()` | `Basis::digest()` | `Projections.basis_digest` |
| The generation store | `generations()` | `generations()` | `Context::generations` | `LoadGenerations` | `Generations.Read()` | `Generations.read()` | `Generations.read()` | `Generations.read()` | `Generations::read()` | `Generations.read` |
| Reuse or generate a value | `Generations.generate` | `Generations.generate` | `Generations::generate` | `Generate` | `Generations.Generate()` | `Generations.generate()` | `Generations.generate()` | `Generations.generate()` | `Generations::generate()` | `Generations#generate` |
| Canonical JSON | `canonicalJson()` | `canonical_json()` | `canonical_json` | `CanonicalJSON` | `CanonicalJson.Write()` | `CanonicalJson.write()` | `JSONValue.canonicalJSON` | `CanonicalJSON.encode!()` | `CanonicalJson::encode()` | `Projections.canonical_json` |
| The basis limits | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` | `MaxBasisParts`, `MaxBasisPartBytes` | `MaxBasisParts`, `MaxBasisPartBytes` | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` | `maxBasisParts`, `maxBasisPartBytes` | `Contract.max_basis_parts()`, `Contract.max_basis_part_bytes()` | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` | `MAX_BASIS_PARTS`, `MAX_BASIS_PART_BYTES` |
| Write a declaration's written form | `Written` | `Written` | `Written` | `Written` | `Written` | `Written` | `Written` | `Written` | `Written` | `Written` |
| A written form's text | `writtenText()` | `written_text()` | `written_text` | `WrittenText` | `Written.Text()` | `Written.text()` | `Written.text()` | `Written.text()` | `Written::text()` | `Written.text` |
| Compose a pipeline of stages | `Pipeline` | `Pipeline` | `pipeline::Pipeline` | `pipeline.Pipeline` | `Pipeline` | `Pipeline` | `Pipeline` | `Pipeline` | `Pipeline` | `Pipeline` |
| A stage's facts | `Stage.facts` | `Stage.facts` | `Stage::with_facts` | `pipeline.Stage.Facts` | `Stage.Facts` | `Stage.facts()` | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency |
| The facts the stages that ran record | `Context.recorded` | `Context.recorded` | `Pipeline::run` | `pipeline.Facts.Recorded()` | `IRecordsFacts.Recorded` | `Pipeline.run()` | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency |
| State the extraction's fluency | `fluency()` | `fluency()` | `fluency::state` | `Fluency()` | `Fluency.State()` | `Fluency.state()` | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency | — not yet: its extractions state no fluency |
| Check an extension preserves the built-in's items | `compose()` | `compose()` | `testing::compose` | `pipeline.Preserve` | `Preservation.Compose()` | `Preservation.compose()` | — no harness, as the per-SDK harnesses are being retired | `Preservation.compose()` | `Preservation::compose()` | — no harness, as the per-SDK harnesses are being retired |
| Report a warning | `warn()` | `warn()` | `Context::warn` | `Request.Warn` | `Request.Warn()` | `Request.warn()` | `Request.warn()` | `Request.warn()` | `Request::warn()` | `Request#warn` |
| A located message | `Diagnostic` | — a dict with its fields, or a string for a message alone | `Diagnostic` | `Diagnostic` | `Diagnostic` | `Diagnostic` | `Diagnostic` | `Diagnostic` | `Diagnostic` | `Diagnostic` |
| The most warnings kept | `MAX_WARNINGS` | `MAX_WARNINGS` | `MAX_WARNINGS` | `MaxWarnings` | `MaxWarnings` | `MAX_WARNINGS` | `maxWarnings` | `Contract.max_warnings()` | `MAX_WARNINGS` | `MAX_WARNINGS` |
| Write to the run's log | `log()` | `log()` | — `eprintln!` writes to stderr, the run's log | `Log` | `Extractor.Log()` | `Extractor.log()` | `Extractor.log()` | `Extractor.log()` | `Extractor::log()` | `Projections.log` |
| Report a failure | `fail()` | `fail()` | `fail` | `Fail` | `Extractor.Fail()` | `Extractor.fail()` | `Extractor.fail()` | `Extractor.fail()` | `Extractor::fail()` | `Projections.fail` |
| The failure, as an error | — `fail()` writes it and exits | — `fail()` writes it and exits | `Failed` | `Failed` | `ExtractorFailedException` | `ExtractorFailedException` | `ExtractorFailure` | `ExtractorFailedError` | `ExtractorFailedException` | `ExtractorFailedError` |
| Estimate tokens, with the definition's estimator | `Request.estimateTokens()` | `Request.estimate_tokens()` | `Context::estimate_tokens` | `Request.EstimateTokens` | `Request.EstimateTokens()` | `Request.estimateTokens()` | `Request.estimateTokens()` | `Request.estimate_tokens()` | `Request::estimateTokens()` | `Request#estimate_tokens` |
| Estimate tokens, with a named estimator | `estimateTokens()` | `estimate_tokens()` | `estimate_tokens` | `EstimateTokens` | `Tokens.Estimate()` | `Tokens.estimate()` | `Tokens.estimate()` | `Tokens.estimate()` | `Tokens::estimate()` | `Projections.estimate_tokens` |
| The token estimator versions | `TOKEN_ESTIMATORS` | `TOKEN_ESTIMATORS` | `token_estimators` | `TokenEstimators` | `Tokens.Estimators` | `Tokens.ESTIMATORS` | `Tokens.estimators` | `Tokens.estimators()` | `Tokens::estimators()` | `TOKEN_ESTIMATORS` |

<!-- end generated: sdk-concepts -->

Where a name differs beyond case, the language requires it. In Go, `NewBasis`,
`LoadGenerations` and `Normalize` avoid colliding with the `Basis` type, the
`Request.Generations` field and the `Extraction` type (`Normalize` is Rust's
`normalize_extraction`). Rust's and Go's failure is `Failed` because Rust's
`Failure` is a tool that failed; both return it as an error, where a script's
`fail()` exits. `Generate` is a function because Go methods can't take type
parameters. `Request.Finish` (Rust's `Context::finish`) is a separate step
because Go keeps the subject checks on the request rather than in package state;
`Run` applies it. C# follows Go's split (`Request.Finish`, `Request.Write`,
`Extractor.Run`); its `Extractor.Fail` returns the `ExtractorFailedException` an
extractor throws. Java follows C#, with its accessors as methods
(`Request.root()`) and an `Extractor.run` overload given streams, which runs an
extractor without ending the process, as a test does. A new SDK adds a column to
the contract, a file to `.sdks/` and a conformance driver. Rust's token helpers
are the reference estimator's own
([`projections-tokens`](../../packages/tokens/README.md)); the others port it,
with every version's weight table, and must give its answers exactly.

## Conformance

One suite holds every SDK to the contract. Its cases are shared, in
`packages/schemas/fixtures/sdk/`, and grouped in families, and its families in
tiers ([`contract.json`](../../packages/schemas/fixtures/sdk/contract.json)
lists both):

<!-- generated: sdk-tiers -->
<!-- prettier-ignore -->
| Tier | Families |
|---|---|
| `core` (required) | `protocol`, `scope-globs`, `round-trip`, `failures`, `result`, `contract` |
| `paths-and-processes` | `declared-paths` |
| `generated-values` | — none yet |
| `tokens` | `tokens` |
| `pipeline` | `composition` |
| `extension-harness` | `preservation`, `well-formed` |
| `redaction` | — none yet |
| `fluency` | `fluency` |

<!-- end generated: sdk-tiers -->

- **`protocol`**: a request (or text) and a revision. A case reads the request,
  then answers accessors, checks the subject's anchors, reports warnings and
  fails or writes an extraction, and expects the values, the failure report or
  the shared message.
- **`scope-globs`**: subject anchors checked against `repository.declaredScope`,
  generated from the runner's own glob matcher (`runtime/scope/corpus.rs`).
- **`declared-paths`**: protocol cases that read paths and check subject anchors
  as a definition declares them: resolved lexically from the project, leaving it
  but never the repository, never read through a link, and refused when they
  hold a `\`, saying to use `/`. A file the revision lists whose name holds a
  `\` is still read. Their revisions also hold files with text, links, and files
  beside the revision a link may lead to; an SDK that reads only from the
  runner's copy with no links in it (its `linkFree` systems in `.sdks/`) is
  given that copy.
- **`round-trip`**: a request or an extraction that uses every property. The SDK
  decodes it into its types and encodes it, unchanged.
- **`contract`**: each of the contract's constants, by name. The SDK answers the
  value it uses.
- **`tokens`**: the token estimator's cases
  ([`token-estimates.json`](../../packages/schemas/fixtures/token-estimates.json)).
- **`well-formed`**: an extraction the extension conformance harness reads,
  checked for the structure every harness promises: closed fields, numbers
  within the safe integers outside `data` and `metadata`, nesting within 50
  levels, `missingInputs` (at most 256, then each in input order, then no two
  the same), and `volatile` and `presentation` as arrays of objects. A case
  expects it well formed, or the shared message for the first problem, which is
  the one the Engine finds first. The cases are generated from the Engine's
  reading (`packages/extractors/sdk/tests/well_formed.rs`), so they can't drift
  from it. Schema names, vocabularies and what declarations mean are the
  Engine's to check, so no case is about them.

Each SDK declares itself in `.sdks/<language>.yaml`: its packages, its
conformance driver, and the tiers it implements. `core` is always required, and
an SDK ships once it passes `core`. A driver is a small program that reads one
case on stdin, `{"family": "protocol", "case": {…}}`, and writes `{"value": …}`
or `{"error": "…"}` on stdout. The runner,
`npm run tools -- test sdk-conformance`, builds each driver, runs every case of
the families of the tiers the SDK declares, and compares the answers with what
each case expects. Before it runs a `protocol` case, it writes the case's files
to a fresh directory, which then replaces the root the request names.

An explicit `--filter` selects cases by a substring of their ID. At least one
must match across the selected SDKs, minus their gaps, or it fails before any
driver builds; one SDK may match none. A filter matching only gaps names them.

A case an SDK doesn't run is a gap, declared with its reason in
[`gaps.json`](../../packages/schemas/fixtures/sdk/gaps.json): a value its types
rule out (Go's `Extraction.Entities` is a slice), or behavior it leaves to the
Engine. A gap for a case that no longer exists fails, and the file's `ceiling`
is the number of gaps. A gap can only be removed: the runner compares the gaps
with the base revision's (the branch a pull request targets), and a gap for a
case an SDK ran there fails. Only a new case, family, tier or SDK may come with
gaps.
