# API compatibility

Status: **adopted** for `api/v0`. Implemented by the
[`api-compatibility` comparator](../../packages/comparators/api-compatibility),
the `contract` facts produced by `dotnet-public-api`, `typescript-public-api`,
`rust-public-api`, `go-public-api`, `graphql-schema`, `swift-public-api`
(Swift's language-specific rules aren't modeled yet, so its changes use the
shared rules) and `mcp-server` (an MCP server's surface; see
[MCP](api-compatibility/mcp.md)), and the
[`api` renderer](../../packages/renderers/api).

When reviewing an API projection, there is one question you want answered first:
**does this change break anyone using the API?** This document explains where
that answer is computed, what it reports, and where it draws the line on what it
can't know.

## The answer: a classification per change

Every changed declaration receives one **compatibility level**:

<!-- prettier-ignore -->
| Level | Meaning | Typical version bump |
|---|---|---|
| `breaking` | Some valid consumer stops compiling, linking or running correctly against the new revision | Major |
| `additive` | New surface that consumers can opt into; nothing that worked stops working | Minor |
| `compatible` | A change that neither breaks consumers nor adds surface (a narrowed return type, a nullability annotation) | Patch |
| `unknown` | The rules can't decide; a person has to look | — |

When relevant, a breaking classification also says **how** it breaks: `binary`
(code compiled against the old revision fails against the new one without
recompiling) or `source` (code fails to compile or compiles with a different
meaning). Only .NET has a binary compatibility boundary distinct from source;
TypeScript, Rust, and Go consumers recompile from source, so their breaks carry
no sub-kind.

Each classification includes a plain-language **reason** ("Return type changed
from `string` to `int`") and the **rule** behind it — an official diagnostic ID
(`CP0002`), an anchor from an official compatibility reference
(`enum-variant-new`), or our own rule name when none exists
(`required-parameter-added`).

## Where it is computed

### The official tools need both revisions at once

Most ecosystems have an official or de facto compatibility checker:

<!-- prettier-ignore -->
| Ecosystem | Tool | What it compares |
|---|---|---|
| .NET | ApiCompat (`Microsoft.DotNet.ApiCompat`, SDK package validation) | Two assemblies |
| TypeScript | None official. `checker.isTypeAssignableTo` answers assignability, but only for two types in **one** program; API Extractor reports exist without a standard for what breaks | — |
| Rust | cargo-semver-checks, implementing the [Cargo SemVer reference](https://doc.rust-lang.org/cargo/reference/semver.html) | Two rustdoc JSON documents |
| Go | `golang.org/x/exp/apidiff`, the Go team's tool | Two package export data sets |
| GraphQL | graphql-js's `findBreakingChanges` and `findDangerousChanges` | Two built schemas |

Every one of these tools is a native **two-revision** program, and Projections
intentionally has no slot for that:

- **Extractors** see only one revision at a time. That's what keeps extractions
  deterministic, cacheable, and reusable in any pairing — reviewers pick which
  two revisions to compare at viewing time (base vs. head, or the last two
  pushes), and precomputing every pair doesn't scale.
- **Comparators** see both extractions, but run as sandboxed rules with no
  filesystem, process, or network access. They can't invoke `dotnet`, `cargo`,
  or `go`.

Supporting those tools directly would require a third component kind — a native,
trusted, two-revision step precomputed for a fixed pair. That breaks
viewing-time comparisons and can't be verified by rerunning, so we ruled it out.

### The decision: compiler facts per revision, official rules per comparison

Because compatibility is a **comparison-level** judgment, it belongs in a
comparator, split along the existing architecture:

```
  revision ──▶ extractor (the ecosystem's own compiler) ──▶ declarations + contract facts ─┐
                                                                                           ├─▶ api-compatibility comparator ──▶ comparison + classification
  revision ──▶ extractor (the ecosystem's own compiler) ──▶ declarations + contract facts ─┘
```

1. **Extractors stay single-revision and deterministic.** Each `*-public-api`
   extractor already asks the ecosystem's compiler (Roslyn, the repo's `tsc`,
   rustdoc, `go/types`) for the public API. It also records each declaration's
   **contract** — the compiler facts official compatibility rules inspect, like
   accessibility, `virtual`, the full base-type chain, parameter names, default
   interface implementations, Rust's `#[non_exhaustive]`, Go struct
   comparability, or unexported interface methods. Everything comes from the
   compiler for that single revision, never guessed from text.
2. **The comparator applies the official rules** across the two contracts.
   `api-compatibility` is a regular comparator file
   ([`api-compatibility.comparator.yaml`](../../packages/comparators/api-compatibility/api-compatibility.comparator.yaml))
   loaded with no special privileges. It ships with the CLI as a built-in
   comparator, which a definition names by ID
   (`"comparator": "api-compatibility"`) and explore proposes for the Go, .NET,
   TypeScript and Rust extractors. It layers classifications onto the default
   baseline without altering correspondence or ordering.

Why not hash each declaration into binary- and source-relevant **fingerprints**?
A hash only tells you _that_ something changed, never _whether it's safe_:
adding an optional parameter and removing a required one both change the hash.
The comparator needs the underlying facts.

Why not embed raw tool inputs (reference assemblies, rustdoc JSON, apidiff
export data) in extraction metadata? The sandboxed comparator still couldn't run
the native tool, the blobs are huge, and we'd still have to reimplement the
rules anyway.

Here are the tradeoffs, candidly:

- The rules are **reproduced, not invoked**. Each ecosystem section below spells
  out which official rules are covered and which aren't. Anything outside them
  is marked `unknown`, never guessed.
- **Hosted views** classify changes too, running the comparator file from the
  PR's base revision in the sandboxed interpreter so a PR can't rewrite its own
  compatibility rules.
- Teams can still run the official tool in CI alongside Projections; this
  doesn't replace it as a release gate.

## Model (`api/v0`)

### Declaration contract

An `api/v0` entity can carry a `data.contract` object of compiler facts. Because
it is part of the entity's content, a contract change marks the declaration
`modified` even if its printed signature looks identical (for example, when a
base class gains a new base or an interface drops its only unexported method).
Extractors only emit facts their compiler actually reports.

The contract describes declarations in language-neutral terms defined in the
[schema reference](../reference/schemas/api.md#contract) and validated by the
Engine (wrong types or unknown fields fail at their path). Every contract names
its kind twice: `declaration` is the shared cross-language kind (`class`,
`interface`, `function`, `method`, `property`, `field`, `variant`, `constant`,
and so on), while `term` is the ecosystem's native word (Rust's `trait-method`,
Go's `func`, .NET's `record class`). Changing `term` counts as a kind change.
The remaining shared facts are:

<!-- prettier-ignore -->
| Fact | Meaning |
|---|---|
| `visibility` | `public`, or `protected` when only subclasses can use it; every contract states it |
| `static`, `abstract`, `sealed`, `readonly`, `required`, `optional` | It belongs to its type; implementers or subclasses must provide it; consumers can't inherit or implement it; consumers can't assign it; creating an instance must set it; it may be absent |
| `nonExhaustive`, `hiddenMembers` | It may gain variants or fields without a breaking change; it has fields or variants consumers can't see |
| `type` | Its type: of a field, property, variable, constant or event, the type an alias names, or the type an implementation is for |
| `value`, `underlying`, `source` | A constant's or enum member's value; the type an enum or defined type is represented by; what a re-export re-exports |
| `access` | A property's accessors (`read`, `write`, `init`), each with its visibility |
| `signatures` | How it is called: parameters (`name`, `type`, `optional`, `variadic`, `default`, and `passing`: by `value` or a .NET reference kind), `returns` and `typeParameters`; one per overload |
| `typeParameters`, `constraints` | Generic parameters (`name`, `constraints`, `default`, a value parameter's `type`); what an associated type must satisfy |
| `supertypes` | What it derives from (`extends`) or implements (`implements`) |
| `attributes` | Attributes or annotations as written; parameters and return values have their own |

Types where values flow (`type`, parameter types, `returns`) take the shape
`{text, union?}` — the language's rendered type text plus resolved union
constituents when available. Facts needed by only one ecosystem live under
`native` (documented per ecosystem below) and are ignored by other ecosystems'
rules. False booleans and empty lists are omitted.

The extraction's `metadata.ecosystem` selects the rule set (`dotnet`,
`typescript`, `rust`, or `go`). If it or the contracts are absent, the
comparator falls back to the shared rules and notes that in `notices`. Missing
facts cause rules that depend on them to return `unknown`.

### Comparison metadata

The comparator returns the baseline comparison enriched with two additions:

- Each entity change's `summary` holds a single-sentence classification so table
  and text views display it even without the `api` renderer.
- `metadata.compatibility` records the full structured breakdown:

```json
{
  "version": 0,
  "ecosystem": "dotnet",
  "rules": "ApiCompat (default mode), reproduced",
  "counts": {"breaking": 2, "additive": 5, "compatible": 1, "unknown": 0},
  "changes": {
    "api:Http:M:Http.Client.Send(Http.Request)": {
      "level": "breaking",
      "kinds": ["binary", "source"],
      "reason": "Return type changed from Response to Task<Response>",
      "findings": [
        {"level": "breaking", "kinds": ["binary", "source"], "rule": "CP0002",
         "reason": "Return type changed from Response to Task<Response>"}
      ]
    }
  },
  "notices": []
}
```

`changes` is keyed by comparison change ID and covers every entity change
(relationship changes aren't classified because `contains` edges just mirror
declarations). Each change's `level` is its most severe finding (`breaking`,
then `unknown`, `additive`, `compatible`), `kinds` unions the kinds of its
breaking findings, and `reason` joins the most severe findings' reasons.
`notices` holds up to 20 sentences about the classification as a whole, such as
missing contracts or an unrecognized ecosystem.

### Rules every ecosystem shares

<!-- prettier-ignore -->
| Change | Level | Rule |
|---|---|---|
| A declaration is removed | `breaking` (.NET: binary and source) | `removed` |
| A declaration is renamed or moved (`declared`, `split` or `merge` correspondence) | `breaking`; code naming the old identity fails | `renamed` |
| A declaration is added | `additive`, unless an ecosystem rule below says adding it breaks | `added` |
| Only a declaration's attributes (`data.attributes`) change, such as the crate a Rust item is re-exported from | `compatible` | `attributes` |
| A declaration changes and no rule explains it | `unknown` | `unclassified` |
| A declaration as its toolchain prints it (`contract.printed`) changes, and no finding beside it is breaking | `unknown` | `printed` |
| A modified declaration uses types that didn't resolve on either side (`contract.native.unresolved`), and no finding is breaking | `unknown`; a breaking finding stands alone | `unresolved` |
| A modified export whose target didn't resolve on either side (a `re-export` of `<unresolved>`) | `unknown`, whatever changed | `unresolved` |
| A member is on one side only, and its container's other side has bases that didn't resolve (`contract.native.incomplete`) | `unknown`, not removed or added | `unresolved` |
| The revisions miss different ambient types or modules (`metadata.missingAmbient`), and a changed declaration, or its container, reaches what they could add to (`contract.native.ambient`) | `unknown`, whatever changed | `ambient` |
| A member is added or removed, and its container reaches what an ambient declaration missing on either side (not an optional peer, `peer "…"`) could add to | `unknown`, as that may declare it | `ambient` |
| The revisions were read by different analyses (`metadata.analysisMode`), and a modified declaration has a finding that isn't compatible | `unknown` | `analysis` |

`contract.printed` is the declaration as the ecosystem's own toolchain prints
it, such as TypeScript's declaration emit
([decision 0043](../../.decisions/0043-public-api-fidelity.md)). It makes a
change the other facts miss visible, as `unknown`, rather than leaving it out.
It is compared only when both sides have it: an older extraction, or one whose
extractor doesn't print it, says nothing, and the Engine doesn't count the fact
appearing or disappearing as a change.

`contract.native.unresolved` lists the types a declaration uses that the
extractor couldn't resolve, as written: `typescript-public-api` writes it when
it reads a project syntax first
([proposal](../design/typescript-public-api-syntax-first.md)) rather than
failing. The rules compare only what the extractor could read, so a finding that
isn't breaking can't be trusted for such a declaration, and its change is
`unknown`, never `compatible`. A breaking finding stands only where the
declaration's own syntax decides it (a parameter now required or removed, a
modifier), and none does where it is marked `<computed>`: its type is one the
checker computes from what didn't resolve, so its shape isn't written. Unlike
`printed`, the mark on one side only is a real difference: a type resolved on
one side and not the other.

Beside the mark, syntax first records what it leaves uncertain:
`contract.native.incomplete`, the bases a class's or interface's members come
from that didn't resolve, or the ambient types that aren't installed when its
bases reach a global they may add to (`types "node"` for `extends Error`), so a
member it lacks may still be inherited; and `contract.native.origins`, where an
export that didn't resolve comes from (the name it asks a module for, the
module, the files and whether it is type-only), so changing what it asks for is
a change under the same public name; and `contract.native.readFrom`, a digest of
the source a marked declaration's type is read from. None is a change on one
side only, as `printed` isn't: an extraction from before they were recorded says
nothing about them. Nor is `contract.native.ambient`, what a declaration reaches
that an ambient types package or module that isn't there could add to, which the
extractor writes, in either analysis, while `metadata.missingAmbient` lists
something.

## Each ecosystem's rules

Each ecosystem's contract facts and the rules over them have a page of their
own:

- [.NET: ApiCompat's default mode, reproduced](api-compatibility/dotnet.md)
- [TypeScript: assignability over the checker's types](api-compatibility/typescript.md)
- [Rust: the Cargo SemVer reference](api-compatibility/rust.md)
- [Go: apidiff's rules](api-compatibility/go.md)
- [GraphQL: graphql-js's rules](api-compatibility/graphql.md)
- [MCP: calls by name](api-compatibility/mcp.md)

## Renderer

When `metadata.compatibility` is present, the `api` renderer surfaces it in four
ways:

- **Summary bar:** shows each nonzero level with its glyph and label, breaking
  first (`⚠ 2 breaking changes · ⊕ 5 additive changes · = 1 compatible change`).
  Clicking a count filters to those changes, hovering shows the rules that
  fired, and any top-level notices appear above the declarations.
- **Row badges and reasons:** each changed declaration's footer displays
  `⚠ Breaking`, `⊕ Additive`, `= Compatible`, or `? Unknown` after its change
  status, with the reason in its tooltip and (in diff view) on a dedicated line
  beneath the signature. Levels fade alongside change emphasis without adding
  extra diff colors.
- **Ordering:** breaking declarations sort to the top of the diff, followed by
  the rest in ID order.
- **Filtering:** a **Breaking only** toggle narrows the list to breaking
  changes.

When no classification is present (such as with the default comparator), the
renderer renders ordinary rows with no extra chrome.

## Testing

- Each ecosystem's comparator rules are unit-tested on small before/after
  declarations across both comparator runtimes.
- Every extractor's native test runs the real toolchain on a before/after
  project and asserts the comparator's classification on every change; those
  same projects drive the `api` renderer's Compatibility scenarios.
- Where the official tool can run locally, native tests cross-check our results
  against it on the exact same pair:
  - cargo-semver-checks (0.51.0, when installed, checked as a minor release)
    emits 7 lints, and every item it flags is classified `breaking` here.
  - apidiff (pinned in `packages/cli/tests/native_tools/go.rs`, invoked via
    `go run` when `PROJECTIONS_APIDIFF=1` is set) flags the exact same 8
    `breaking` changes as incompatible and the other 4 as compatible.
  - ApiCompat (`Microsoft.DotNet.ApiCompat.Tool` 10.0.403, installed to a
    scratch tool path when `PROJECTIONS_APICOMPAT=1` is set, with the two opt-in
    rules enabled) matches every `breaking` classification except two: a
    constant's value (which is outside ApiCompat's scope) and an enum member's
    value (CP0011, which is documented but not emitted by this version).
