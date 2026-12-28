# TypeScript public API: syntax first

Status: **proposal**, with a working prototype behind an option. Nothing here
changes the built-in's default. This note proposes a change of principle for
`typescript-public-api`: read the public API from the source as written, ask the
checker only what the source can't say, and keep every failure local to the
declaration it affects.

## The problem

Since December 5, setup trials on public repositories have filed 49 bugs against
`typescript-public-api`: 1 blocker, 28 major and 20 minor, 11 of them still
open. No other component has as many. They fall into two groups, plus reports
about explore and sweeps that don't concern the extractor itself.

<!-- prettier-ignore -->
| Group | Bugs | Blocker | Major | Minor | Open |
|---|---|---|---|---|---|
| 1. The whole extraction fails | 20 | 0 | 16 | 4 | 4 |
| 2a. Wrong text: types printed from the checker, not as written | 7 | 1 | 3 | 3 | 0 |
| 2b. Model and entry point gaps | 7 | 0 | 4 | 3 | 4 |
| Explore, sweeps and other tools | 15 | 0 | 5 | 10 | 3 |

**Group 1: the whole extraction fails.** That's 16 of the 28 majors. The
extractor builds a fully type-checked program from the repository's sources at
every revision, and treats any error in a file that declares the API, any error
in the configuration, and any type it can't resolve as fatal. Historical
revisions of real repositories often don't meet that bar:

<!-- prettier-ignore -->
| Class | Majors | What failed | Fixed so far by |
|---|---|---|---|
| Dependencies, or the repository's own workspace packages, not installed or not built | 2 | `TS2307: Cannot find module 'hono'` on every revision without the prepare steps | [#602](https://github.com/githubnext/projections/pull/602), [#769](https://github.com/githubnext/projections/pull/769) |
| Generated sources not generated | 1 | A database client or an entry point that a codegen step writes | [#498](https://github.com/githubnext/projections/pull/498) |
| Configuration the program depends on | 2 | `paths` aliases, a tsconfig broader than the API, a generated tsconfig, conflicting ambient declarations (`TS6200`) | [#609](https://github.com/githubnext/projections/pull/609); one open |
| Type errors inside a dependency's declarations | 1 | wrangler, bun-types and miniflare under `skipLibCheck: false` | [#596](https://github.com/githubnext/projections/pull/596) |
| Type errors in the project's own declaring files | 2 | `TS7006` implicit any under `strict`; implicit any treated as unresolved | [#529](https://github.com/githubnext/projections/pull/529), [#596](https://github.com/githubnext/projections/pull/596) |
| Unresolved types the compiler accepts, or the extractor misjudged | 4 | astro's `@ts-ignore`d optional peer; namespace members and import aliases reported as unresolved | [#432](https://github.com/githubnext/projections/pull/432), [#508](https://github.com/githubnext/projections/pull/508), [#1667](https://github.com/githubnext/projections/pull/1667) |
| Modules TypeScript has no declarations for | 1 | An entry point re-exporting a `.vue` component | Open |
| The cost of checking the whole program | 3 | Out of memory on a grouped definition, timeouts | [#508](https://github.com/githubnext/projections/pull/508), [#515](https://github.com/githubnext/projections/pull/515); one open |

The four minor bugs in this group are about the failure itself: a report that
blamed missing dependencies when the cause was generated output, or that never
reached the user.

Each fix carved out one more exception.
[#1667](https://github.com/githubnext/projections/pull/1667) has the right
shape: record the type as unresolved, add a limitation, carry on. But it applies
to one case (an error the declarations tell TypeScript to ignore), the
implicit-any rules to another, and every other unresolved type still fails the
extraction.

**Group 2a: wrong text.** Signatures print the checker's resolved types rather
than what the declaration writes, so the text shifts with things that aren't API
changes: union order following unrelated code
([#591](https://github.com/githubnext/projections/pull/591)), an enum written as
its literal values when it's optional
([#611](https://github.com/githubnext/projections/pull/611)), an indexed access
inlined into 43 signatures
([#618](https://github.com/githubnext/projections/pull/618)), `__0` for a
destructured parameter and `never` printed as `undefined`
([#606](https://github.com/githubnext/projections/pull/606),
[#614](https://github.com/githubnext/projections/pull/614)), and an absolute
`import("/checkout/…")` path that made the Engine reject every extraction of one
repository ([#1659](https://github.com/githubnext/projections/pull/1659)). Each
is fixed; each fix is one more rule for turning the checker's types back into
what the source said.

**Group 2b: model gaps** (a compound component's statics, a wildcard export's
excluded subpaths) are what
[decision 0043](../../.decisions/0043-public-api-fidelity.md) and
[public API fidelity](public-api-fidelity.md) address: `contract.printed` makes
a change the model misses visible. This proposal keeps that and doesn't try to
close those gaps.

Group 1 is the one this proposal is about, and it gets the larger change. Group
2a comes along because the same principle answers it.

## Settled decisions this touches

- [0002](../../.decisions/0002-runs-last-in-ci.md), Projections runs last in CI,
  after the team's setup, and
  [0003](../../.decisions/0003-ci-job-projects-own-commit.md), a CI job projects
  only its own commit: in the CI flow they describe, dependencies are installed
  and generated code exists, so the checked analysis succeeds. Most group 1 bugs
  come from outside that flow: comparing against a materialized historical
  revision, a sweep that hasn't run prepare steps, a group too large to check.
  Syntax first installs nothing and runs no setup; it changes what an extraction
  does when setup is incomplete, and nothing when it is complete.
- [0016](../../.decisions/0016-like-a-test-runner.md), Projections runs code
  like a test runner: unchanged. The compiler reads sources and runs none of the
  repository's code, so no `--trust` is involved either way. The principle isn't
  adopted to avoid running code; it's adopted because a whole-program check is
  the wrong failure boundary for a public API.
- [0017](../../.decisions/0017-correctness-over-zero-setup.md), correctness
  before zero setup: this is the record closest to tension with the proposal,
  and the reason it doesn't conflict is worth stating. Syntax first still needs
  the project's own `typescript`, and still fails without it. Where the
  dependencies are installed, it draws the same declarations under the same IDs
  with the same contract facts (measured below); only some signature text
  changes. Where they aren't, it gives a partial extraction in which every
  declaration it couldn't read is marked, and `api-compatibility` classifies a
  change to one `unknown`, never `compatible`. That is the honest `unknown` 0017
  prefers to a confident silence. It never trades a correct answer for a
  convenient one: an extraction that used to succeed is unchanged in what it
  claims.
- [0018](../../.decisions/0018-integrations-as-extractors.md), integrations are
  extractors in their ecosystem's language: unchanged. The work stays in the
  TypeScript helper, with the project's own compiler.
- [0019](../../.decisions/0019-extractors-are-stage-pipelines.md) and
  [0021](../../.decisions/0021-built-ins-from-public-parts.md), stage pipelines
  and built-ins from public parts: the prototype changes no stage and adds no
  private path. The analysis takes a mode (`ANALYSIS.syntaxFirst`), which
  `extract` and `main` accept, so a team's composition runs syntax first with
  its own stages. Making the failure policy a named stage of its own is an open
  question below.
- [0009](../../.decisions/0009-public-sdks-for-first-party.md) and
  [0035](../../.decisions/0035-sdk-functions-for-built-ins.md): what the
  prototype adds (`ANALYSIS`, `ExtractOptions`, `UNRESOLVED_FACT`) is public in
  the SDK's `typescript-public-api` library and documented there.
- [0043](../../.decisions/0043-public-api-fidelity.md), a public API change is
  never silently invisible: kept whole. IDs stay unique or the extraction fails
  (two exports with one ID and different surfaces still fail, syntax first or
  not); `contract.printed` is untouched. The principle's "fails only when an
  entry point can't be found or parsed" is therefore "…or when 0043's identity
  rule is broken". A type that didn't resolve is a new way for a change to be
  invisible: the mark and its comparator rule exist so it isn't silent.
- [0012](../../.decisions/0012-additive-schemas.md), additive schemas: the
  prototype's mark is `contract.native.unresolved`, inside the existing
  free-form `native` object, so no schema changes. Promoting it to a shared
  contract fact later is an additive change, readers first, as `printed` was.
- [0048](../../.decisions/0048-deprecation-optional-before-1-0.md) (which
  superseded 0030): a comparison across extractor versions shows the diff,
  attributed to the version change. `typescript-public-api` isn't a bundled Rust
  extractor, but its output changes the same way: see [Migration](#migration).
- [0015](../../.decisions/0015-synthetic-fixtures.md), synthetic fixtures: the
  fixtures below are written by hand, one per failure class, and none is copied
  from the repositories where the class was found.
- [0034](../../.decisions/0034-failure-summaries-are-the-sdks-words.md): the
  failures that remain use the existing failure report, in the SDK's words. The
  new limitation names the types that didn't resolve, as #1667's limitation
  already does.

## The principle

**Syntax first, checker second, failures local.**

1. **Exports, declarations and members come from the source as written**: the
   parser and the binder, which every file has whether or not its program
   type-checks.
2. **A declared type annotation prints as written.** Each name in it is resolved
   by the checker and written by its canonical name (so an import alias reads as
   what it imports, and a module reference is normalized as `printed` normalizes
   it). Union members are in text order and arrays are `Array<T>` /
   `ReadonlyArray<T>`, as today, so spelling alone never shows as a change.
3. **The checker fills in only what syntax can't say**: a type that is inferred,
   what a re-export or alias resolves to, a type that depends on a type
   parameter (so an inherited member of an instantiated generic keeps its
   arguments), a type computed from a value's (`Static<typeof schema>`,
   `(typeof NAMES)[number]`, `keyof typeof tokens`), a member keyed by a value,
   and a declaration this package doesn't export, which is expanded while short,
   as today. Contract facts that compatibility rules judge (union constituents,
   primitives, array kinds) stay the checker's wherever the types resolve.
4. **Anything the checker can't resolve is marked on the declaration that uses
   it** (`contract.native.unresolved`, the names as written), written as the
   declaration writes it, or `<unresolved>` where the type is inferred, and
   listed in a limitation. It never fails the extraction.
5. **Extraction fails only when an entry point can't be found or can't be
   parsed** (and, under 0043, when two declarations would share an ID).

The program is no longer type-checked as a whole. TypeScript's errors in it no
longer fail the extraction or get listed, except configuration, global and
syntax errors, which are cheap and become limitations.

Every existing exception collapses into rule 4: #1667's ignored errors, the
implicit-any rules for untyped JavaScript and for `noImplicitAny: false`, the
judgment of which files "declare the API", and the guidance about
`skipLibCheck`. Each becomes one more way a name doesn't resolve, marked where
it's used.

## The prototype

On the branch `ts-api-syntax-first` of this repository. The default composition
and the default analysis are unchanged; syntax first is
`extract(context, compose, {mode: ANALYSIS.syntaxFirst})`, or
`run(compose, {mode: ANALYSIS.syntaxFirst})` for a custom extractor.

- **No whole-program check.** `projectFor(…, {check: false})` builds the same
  programs and collects only their options, global and syntax diagnostics; the
  checker answers only what the stages ask of the API's declarations
  ([`programs.ts`](../../packages/extractors/typescript-support/src/typescript/programs.ts)).
- **Annotations from syntax.** A printer walks the annotation's syntax and asks
  the checker about each name
  ([`syntax.ts`](../../packages/extractors/typescript-support/src/typescript/syntax.ts),
  [`syntax-nodes.ts`](../../packages/extractors/typescript-support/src/typescript/syntax-nodes.ts)).
  The renderer uses it for every annotation (parameters, returns, properties,
  type aliases, annotated variables, heritage clauses). The contract keeps the
  checker's constituents when everything resolves, and the written constituents,
  with what the checker knows of each, when something doesn't
  ([`contracts.ts`](../../packages/extractors/typescript-support/src/typescript/contracts.ts)).
- **Marks, per entity.** Whoever renders a declaration collects what it met
  ([`met.ts`](../../packages/extractors/typescript-support/src/typescript/met.ts));
  an export or member is marked with the names it uses that didn't resolve, or,
  for an inferred type, the name its nearest enclosing declaration writes. An
  export whose target didn't resolve (`export {Client} from './generated'`) is
  drawn as a `re-export` of `<unresolved>`, marked with the module and name.
- **Judged locally.** The extraction fails only on an entry point that doesn't
  parse; a declaration in another file that doesn't parse is marked; every mark,
  and every remaining compiler error, is a limitation and a warning
  ([`syntax-first.ts`](../../packages/sdk/src/extractors/typescript-public-api/syntax-first.ts)).
- **Compatibility.** `api-compatibility` gains one rule, `unresolved`: when
  either side of a modified declaration is marked, a breaking finding stands and
  anything else becomes `unknown`, "Types it uses didn't resolve (…), so the
  rules can't tell what changed", never `compatible`
  ([comparator](../../packages/comparators/api-compatibility/api-compatibility.comparator.yaml),
  with a test case).

## Options

- **A. Keep fixing each case.** Every class above has been fixed at least once;
  four are still open. Cheap per fix, but the classes don't run out, every fix
  adds a rule a reader must know, and an extraction still fails whole for one
  type in one file.
- **B. Keep the checked program, make failures local.** Turn every fatal error
  and unresolved type into a mark and a limitation, but keep the whole-program
  check and the checker's printing. It fixes most of group 1 with less change in
  output. It doesn't fix the cost (out of memory, timeouts) or group 2a, and "an
  error in a file that declares the API" still needs a rule for which errors
  matter to which declaration; the prototype's attribution is by what each
  declaration's rendering met, which B would need too.
- **C. Syntax first** (the prototype). Fixes group 1 by construction and group
  2a's class of bug for annotated declarations. Costs a one-time text change
  (below) and a larger renderer surface: two printers, the syntax one for
  annotations and the checker's for everything else.
- **D. Isolated declarations (`ts.transpileDeclaration`).** TypeScript 5.5 and
  later emit a declaration file per source file from syntax alone, under
  `isolatedDeclarations` rules, and report (`TS9010` and others) each
  declaration whose type needs inference. A quick trial emits annotated
  declarations exactly as written, infers literals and simple object types, and
  writes `any` with a diagnostic otherwise. It is a good fit for
  `contract.printed`: syntax first for every declaration it can emit, the
  checker's declaration emit for those it reports. It can't replace the
  renderer: it resolves no names (so it can't tell an unresolved type from a
  resolved one, or write an import alias canonically), and it isn't available in
  TypeScript 5.0 to 5.4, which the extractor supports. Recommended as a
  follow-up for the `printed` stage, not as the analysis.
- **E. TypeScript 7 (the native compiler).** It has no JavaScript compiler API
  today, and the extractor reads a TypeScript 7 project with the TypeScript 6
  API package beside it. Syntax first doesn't change that. It does shrink what
  the extractor needs from a checker to a few questions (what does this name
  resolve to, what is this inferred type), which is the shape a future
  language-server style API to the native compiler would answer best, so a later
  port would be smaller.

Recommendation: **C**, rolled out readers first (below), with D for `printed`
later.

## Fixtures

One synthetic package per class, in
[`syntax-first.ts`](../../packages/sdk/test/typescript-public-api/syntax-first.ts),
each tested by
[`typescript-public-api-syntax-first.test.ts`](../../packages/sdk/test/typescript-public-api-syntax-first.test.ts)
in both modes. TypeScript 5.9.3.

<!-- prettier-ignore -->
| Fixture | Class | Checked | Syntax first |
|---|---|---|---|
| `missing-dependency` | A dependency the API names isn't installed | Fails: `TS2307` | 8 entities; 3 marked (`Hono`, `MiddlewareHandler`; a class extending `Hono`) |
| `ungenerated-client` | Generated sources not generated | Fails: 3 errors, `TS2307` | 4 entities; 3 marked (two re-exports of the missing module, a function using `User`) |
| `generated-tsconfig` | The tsconfig extends one a tool generates, with its `paths` | Fails: `TS5083` | 3 entities; 1 marked (`Session`, behind a `paths` alias); the config error a limitation |
| `dependency-declaration-errors` | A dependency's declarations have type errors | Fails: `TS2430` in `node_modules` | 1 entity, none marked |
| `ignored-optional-peer` | A dependency `@ts-ignore`s a missing optional peer | 4 entities (#1667's exception) | 4 entities; 1 marked (`DevToolsConfig`) |
| `untyped-module` | A type from untyped JavaScript, without `noImplicitAny` | 2 entities (the implicit-any exception) | 2 entities; 1 marked (`Transport`) |
| `implicit-any-parameter` | An untyped parameter under `strict` | Fails: `TS7006` | 1 entity: `app: any`, as the compiler types it; not marked |
| `type-error-in-implementation` | A type error in a function body, in a declaring file | Fails: `TS2322` | 1 entity, none marked |
| `non-typescript-module` | An entry point re-exports a `.vue` component | Fails: `TS2307` | 2 entities; 1 marked (the re-export) |
| `whole-program` | A tsconfig that includes 400 test files beside a one-function API | 1 entity | 1 entity, about 4% less memory; no clear difference in time at this size |
| `unbuilt-entry-point` | The entry point is uncommitted build output (boundary) | Fails | Fails, the same report |
| `unparsed-entry-point` | The entry point doesn't parse (boundary) | Fails: 6 errors | Fails: its 1 syntax error |

Where both extract, both draw the same IDs, and every fixture syntax first
extracts lists every entity it draws. Nine more fixtures, added for what the
measurements on public repositories found, are listed under
[Measured on public repositories](#measured-on-public-repositories), and eight
more, with nine comparisons, under [Review](#review).

## Measurements

The script
[`tools/scripts/typescript-public-api-syntax-first.mjs`](../../tools/scripts/typescript-public-api-syntax-first.mjs)
runs both analyses over revisions of repositories, each in a child process of
its own: for each revision, whether each extracted, the entities each drew, how
many of the entities both drew differ in their signature or `contract.printed`,
how many syntax first marked, and the time and peak memory each took. A revision
is materialized with `git archive`, as the runner materializes one;
`node_modules` are lent from the working tree, as the runner lends them, or,
with `--bare`, nothing is installed but `typescript`.

```sh
npm run tools -- build packages/sdk
node tools/scripts/typescript-public-api-syntax-first.mjs \
  tools/scripts/typescript-public-api-syntax-first.targets.json [--fixtures] [--bare] [--json out.json]
```

On this repository's own TypeScript APIs: the `self-authoring-sdk` projection
(`@githubnext/projections-sdk`), `@githubnext/projections-machine` and
`@githubnext/projections-renderer-kit`, at HEAD, two releases and three commits
from the week before, with the working tree's packages lent:

<!-- prettier-ignore -->
| Revision | Checked | Syntax first | Signatures differ | Printed differs | IDs on one side only |
|---|---|---|---|---|---|
| self-authoring-sdk, HEAD | Fails: 7 errors (`TS2307`, an unbuilt workspace package) | 3,475 (1 marked) | | | |
| self-authoring-sdk, v0.12.0 | Fails: 7 errors | 3,475 (1 marked) | | | |
| self-authoring-sdk, v0.10.0 | 3,159 | 3,159 | 102 | 0 | 0 |
| self-authoring-sdk, 7d58e59e1 | 2,959 | 2,959 | 97 | 0 | 0 |
| self-authoring-sdk, 6e27a4412 | 2,605 | 2,605 | 81 | 0 | 0 |
| machine, 4 revisions | 91 | 91 | 1 | 0 | 0 |
| renderer-kit, 4 revisions | Fails: 372 to 654 errors | 1,143 to 1,831 (249 to 370 marked) | | | |

This repository reproduces the most common class itself. In a materialized
revision, `@githubnext/projections-schemas` and `-machine` resolve to the
revision's own workspace packages, whose declarations are build output that
isn't committed. The checked analysis fails on every revision of the renderer
kit; syntax first extracts it and marks the declarations that use those types
(`Entity` 57 times, `EntityChange` 56, …).

With `--bare` (nothing installed but `typescript`), the checked analysis fails
on all 13 revisions and syntax first extracts all 13: 2,418 to 3,254 entities of
the SDK with 185 to 224 marked (`Static` from TypeBox 86 times, `ReactNode` 55),
all 88 of the state machine library's with none marked, and the renderer kit
with 319 to 459 marked. (Before the fixes under
[Measured on public repositories](#measured-on-public-repositories), the SDK had
39 more entities bare, all index signatures a missing base invented.)

**Where both extract, the IDs are identical and `printed` is unchanged.** The
signatures that differ (3.2% of the SDK's entities, 1 of the machine
library's 91) are written as their declarations write them:

- 95 of the SDK's 102 at v0.10.0 are shorter: a name the source writes instead
  of its expansion, such as `basis: Basis` for
  `basis: Readonly<Record<string, string>>`, `icon?: IconName | undefined` for a
  union of 100 string literals, `sort: Exclude<TableSort, null>`,
  `class RendererBoundary extends Component<BoundaryProps, State>` without the
  defaults the checker fills in, and an exported alias of an alias
  (`GraphAlignment`) that the checker collapses into the type it names.
- The other 7 keep a type the source computes
  (`NonNullable<Definition["inputs"]>`, `ComparisonModel["steps"][number]`) or
  an unexported alias the checker had named only because it recurs.
- The machine library's one is `ignore: unique symbol`, as declared, for the
  checker's `typeof ignore`.

The contract's union constituents are still the checker's, so a member added to
`IconName` still changes every declaration that uses it in its contract, where
`api-compatibility` reads it, though the signature text no longer shows it
there.

**Cost**: on the SDK, the largest API measured, syntax first used 8% to 25% less
peak memory on every run (577 MiB against 767 MiB bare at HEAD, 929 MiB against
1,010 MiB lent) and was faster on every run (4.0 s against 5.8 s bare at HEAD).
On the smaller machine library and renderer kit, memory was at most 2% higher
and up to 11% lower, and time was mixed either way; these runs shared a busy
machine, so differences of a few hundred milliseconds are noise. The gain is the
whole-program check, so it grows with the code outside the API: tests, scripts
and examples a broad tsconfig includes.

Runs on public repositories' histories, the corpora the bugs came from, are
next; the script takes a targets file for them.

## Measured on public repositories

Eight TypeScript repositories were measured with the script above, each at six
recent commits and one older release, with their dependencies installed and with
nothing installed: vite, astro, NestJS (two packages), hono, Primer React, zod,
excalidraw and SvelteKit. Where both analyses extracted (48 runs), the IDs were
identical every time and `contract.printed` never differed. Signatures differed
for 4.8% to 13.1% of entities (zod the most), mostly shorter: a name the source
writes for its expansion, such as `keyof Plugin` for a 60-member union or
`ErrorHttpStatusCode` for a union of enum members. Syntax first extracted every
revision of vite, astro, NestJS, hono, Primer, zod and SvelteKit (from its
source entry points) in both modes. Without dependencies the checked analysis
extracted only zod, which has none.

The runs found defects in the prototype, each now fixed and covered by a
synthetic fixture:

<!-- prettier-ignore -->
| Found | Fix | Fixture |
|---|---|---|
| A mapped type's members were written as the property they map (vite's plugin hooks lost `ObjectHook<…>` and `Promise`) | An annotation is used only when it states the member's own type (main has since adopted the same rule for both analyses, [#1708](https://github.com/githubnext/projections/pull/1708)) | `mapped-members-and-own-aliases` |
| An alias of an unexported generic alias was written as itself (`type PluginOption = PluginOption`) | An alias's own right side is written out, never by the alias's name | same |
| A function type the checker wrote inside a union lost its parentheses | Checker text is grouped as a union or intersection operand | same |
| A destructured parameter kept the source's spacing (`({position}: …)`) | Patterns and names print canonically | same |
| A renamed import written by its canonical name was captured by a type parameter (`RouteId extends RouteId \| null`) | Where the canonical name is shadowed, it is qualified by its module (second run, below) | `import-alias-beside-a-type-parameter` |
| An inferred implicit `any` was marked (NestJS `isUUID`), and a JSDoc `@overload`'s return was read from its `@return` tag (SvelteKit `error`, `fail`) | Written `any` and unmarked; the checker gives JSDoc signatures | `inferred-implicit-any-and-jsdoc-overloads` |
| `export *` from a module that didn't resolve drew nothing and wasn't marked (astro `./zod`: 6,304 entities to 2) | Drawn as one marked entity, `* from "zod/v4"` | `unresolved-star-export` |
| An interface whose base resolves but is built from one that didn't lost its members unmarked (Primer: 308 members) | Marked with every unresolved type its bases reach, at any distance | `unresolved-base-at-a-distance` |
| A base that didn't resolve invented `[key: string \| number \| symbol]` index signatures (21 entities in Primer) | Not drawn | same |
| Nested unexported types took exponential time (excalidraw did not finish) | Expansions are remembered (below) | `nested-unexported-types`, `mutually-recursive-unexported-types` |
| A stage failure was reported as the compiler's errors, which don't fail syntax first | Reported as itself | |

**Cost.** Each time an unexported type was named, its whole expansion was
rendered, nested unexported types included, before it was checked against the
320-character budget, so the work grew exponentially with nesting, in both
analyses. Every attempt is now remembered: its text, or that it ran past the
budget, with the unresolved types it met, which are recorded again for whoever
names it next. The key is the type, the name that spells it, how deep it
started, the declaration and type-parameter scopes being rendered, and which of
the types it checked for (to write by name where they recur) were around it. It
is reused only where exactly those are around, so every check, and with them the
whole expansion, runs the same. One whose unresolved type is judged by a
declaration outside it isn't remembered. The text is exactly what expanding
again would give: the output is byte-identical with and without the memory, in
both analyses, on the fixtures and on this repository's own APIs. The first
version, which remembered only expansions that ran past the budget and met no
type around them, is what the checked analysis ships
([#1743](https://github.com/githubnext/projections/pull/1743)); the second run
showed why that wasn't enough.

**Not a syntax-first defect.** SvelteKit's default definition, with entry points
from `exports`, names its committed dts-buddy bundle, which the package's
tsconfig doesn't include. Both analyses fail with the same "missing or outside
the selected tsconfig program". On the revisions where the compiler reported
errors, the checked analysis reported those errors instead, which made it look
as if it had found the entry point. The extractor reads such a bundle when
`inputs.entrypoints` names it; finding it from `exports` alone is a change for
both analyses.

### Second run

The same repositories were measured again with these fixes. (a)–(g) held on real
code, IDs were again identical and `contract.printed` never differed, and main's
checked analysis and the prototype's agreed in all 146 runs. It found four more
problems, each now fixed with a synthetic repro or fixture. The times below are
from synthetic repros on one laptop (Node.js 26, TypeScript 5.9.3); the
repositories themselves need measuring again.

<!-- prettier-ignore -->
| Found | Fix | Before → after |
|---|---|---|
| Syntax first became slower than checked on zod (1.32×, from 0.88×): the shadow check listed every name in scope, lib's globals included, at each qualified reference (about 45,000 times, 30% of the time) | A name is looked up through the declarations around it, and each file's names are listed once | 3,000 references over `core.T<n>`: 4.7 s → 2.1 s (checked: 3.2 s), the same output |
| excalidraw's largest definitions still didn't finish, or ran out of heap bare: 99.8% of expansions past the budget met a type around them, so none was remembered, and expansions that fit were never remembered at all | Every attempt is remembered by the context it depends on (above) | 8 element kinds and 3 helpers, mutually recursive: checked 34.7 s → 4.6 s, syntax first 8.4 s → 1.1 s; attempts at 6 kinds 1.02 million → 301,000 and characters rendered 220 million → 36 million (checked), the same output |
| Where the canonical name was shadowed, syntax first wrote the source's local name, which readers can't write (`WebSocketTypes`, `MinifyOptions$1`, `core.SomeType`) | The name is qualified by its module: the package a written import names (`import("zod/v4/core").SomeType`), else the declaring file's module (`import("ws").WebSocket`), else `globalThis` | `local-names-where-the-canonical-one-is-shadowed` |
| An indexed access of an indexed access was grouped twice (`((A \| B)["metadata"])["type"]`) | Syntax-written text that binds tightly isn't grouped again | `indexed-access-of-an-indexed-access` |

The memory is a fix for both analyses; on everything measured its output is
unchanged, so it could ship to the checked analysis on its own, as the first
version did. What it doesn't change: an expansion past the budget is still
rendered whole once before it is compared with the budget. On the synthetic
shapes that is now most of what's left (78 million characters at 8 kinds,
checked); a renderer that stopped early would need every part of the text
tallied as it is built. A per-extraction cap on characters, writing names once
it's reached, would bound the time for certain, but would change text depending
on what was rendered first, so it isn't proposed unless the measurements need
it.

### Third run

With the second run's fixes, syntax first was faster than checked on zod (0.90×
installed, 0.87× without dependencies) and used less memory. Both of
excalidraw's largest definitions finished with dependencies installed (80 s and
37 s), with no ID or printed differences, and main's checked analysis matched
the prototype's in all 50 runs where both succeeded. Without dependencies, both
definitions still ran out of a 4 GiB heap within about a minute, where checked
fails in seconds on TypeScript's errors.

The likely cause is the lists of unresolved types the memory keeps. A remembered
expansion kept every unresolved type it met as often as it met it, replays
included, and each replay pushed its whole list into every collection around it,
so the lists multiplied with how deeply expansions nest. With dependencies
installed the lists are empty, which is why only the bare runs abort; and the
abort came sooner than in the second run, which had no such lists. Each
collection now keeps a type once (a class's members each take what they met),
with the same output. On a synthetic shape without dependencies, peak memory
falls from 677 MiB to 363 MiB and the longest list from 2,299 entries to 27. A
fourth run confirmed it on excalidraw without dependencies: the 9-package group
now finishes in 32.0 s with a peak of 1,202 MiB (1,714 entities, 664 marked) and
`packages/excalidraw` in 12.4 s with 657 MiB (256 entities, 129 marked), where
checked fails on TypeScript's errors. With dependencies installed nothing
changed: the same signature differences as the third run, and no printed or ID
differences. Should a run run out of heap again,
[`tools/scripts/gc-object-stats.mjs`](../../tools/scripts/gc-object-stats.mjs)
summarizes what V8's `--trace-gc-object-stats` logged as alive at the last
collection.

It also found three module-qualified names consumers can't resolve, each now
fixed with a fixture that failed before. Where a canonical name is shadowed, the
name written is, in order:

- the name the API exports the declaration by, or a namespace around it
  (`SocketExport`, `WebSocket.MessageEvent`);
- the package the written name imports (`import("react").MouseEvent`; an
  `export =` module's default import is the module itself, never `.default`);
- where it's declared: a module declared by name, a module file by the specifier
  the source writes or the path from the writing file (`import("./local.js")`,
  not the bare `import("local")`), or the global scope only when it really is
  global (a module's own namespace, as in an `export =` module, is not).

One cosmetic difference is fixed too: a union member another member absorbs
(`"baseline"` beside a `Target` that includes `string`) is left out, as the
compiler leaves it out, so `target?: "baseline" | Target | false` is written
`target?: Target | false`, as checked writes it
(`union-member-a-wider-member-absorbs`). Where a member didn't resolve, every
member is kept.

### Fifth run

IDs were identical in all 50 extractions where both analyses succeeded, and the
third run's four repros were fixed on real code. It found two more names a
consumer can't resolve, both for a dependency's declarations, each now fixed
with a fixture that failed before:

- A name through a dependency's UMD global (`React.KeyboardEvent` without an
  import, beside the DOM's `KeyboardEvent`) was written by its declaration file,
  `import("@types/react/index")`. A dependency's file is now written by the
  specifier its package's manifest exposes it at: `exports`, else `types` or
  `typings` (any path, where there's no `exports`), with a type package's name
  standing for the package it types. That gives `import("react").KeyboardEvent`
  (`shadowed-name-through-a-umd-global`).
- A name a dependency imports from a chunk of its own bundle
  (`interface MinifyOptions extends MinifyOptions$1`, from rolldown's
  `./parse-….mjs`) was written by that relative path, which resolves only inside
  the dependency. A file the manifest doesn't expose has no spelling a consumer
  can import, so the name is written as the dependency writes it, `Options$1`
  (`shadowed-name-inside-a-dependency`).

**Time.** Installed, syntax first took 1.03× to 1.13× checked's time on
excalidraw and at most 1.03× elsewhere. (The bare ratios, 1.19× to 1.87×,
compare a full extraction with checked's failure after type-checking.) On this
repository's renderer kit, the most comparable API here, syntax first is faster
overall (6.3 s against 7.9 s), because it skips the semantic diagnostics (1.3
s), but its rendering stage takes about 11% longer (1.70 s against 1.53 s). Most
of that is in writing each annotation: where checked writes an annotation by
reference and keeps the reference opaque in its contract, syntax first writes it
as written and also computes the checker's constituents for the contract, which
for a union of unexported types means expanding each. On an API whose rendering
dominates, as excalidraw's does, that isn't offset. Whether it is excalidraw's
whole difference needs a profile of excalidraw itself:
[`tools/scripts/cpu-profile-diff.mjs`](../../tools/scripts/cpu-profile-diff.mjs)
compares two `--cpu-prof` profiles by each function's inclusive time. If it is,
writing a reference's contract as checked does (opaque) would remove it, but
would change what syntax first's contracts say about unions an annotation names.

### Sixth run

The UMD fix held on real code. The bundled-chunk fix didn't, in the
measurement's real setup: the runner lends a revision the checkout's
`node_modules`, which the compiler reads through its own path mapping, so the
manifest wasn't found where the revision's path pointed and the package was
taken to have no `exports`. Manifests now come from the texts the compiler read,
and a package whose manifest it didn't read is written as the source writes it
(`shadowed-name-inside-a-lent-dependency`, whose dependency the test lends from
a checkout of its own).

A profile of excalidraw's nine packages installed (80.0 s against checked's 71.1
s) didn't support the theory above: `syntaxFact` and `checkerFact` ranked far
down. The extra was syntax first's own printer, reaching unexported types'
expansions through members' annotations (`member` → `written` → `reference` →
`checkerText` → `budgeted`), and, by self time, the proxy around the compiler
API (3.7 s more), the expansion memory (2.2 s) and `getTypeFromTypeNode` (1.2
s). The proxy now copies the compiler's exports onto the object every helper
reads once a compiler is selected, so a read is a plain property's, and the
printer reads each node's type, and whether it writes a type parameter, once.
Neither changes any output. Why syntax first reaches more expansions than
checked on excalidraw isn't known yet: it reaches far fewer on every synthetic
shape tried and on this repository's APIs.
[`tools/scripts/cpu-profile-callers.mjs`](../../tools/scripts/cpu-profile-callers.mjs)
attributes a function's time to the paths that call it, and comparing the two
analyses' paths into `budgeted` should show which annotations it is.

**Separately, not syntax first's:** SvelteKit's definition that names its
committed dts-buddy bundle fails in both analyses in every run, since the bundle
isn't in the package's tsconfig program (see the first run, above).

**Still open:**

- Ambient types that aren't installed (no `@types/node`) still remove what they
  add without a mark: Node's `Error` statics, 9 entities in hono and 47 in zod.
  (Marked since: see [Ambient types](#ambient-types).)
- The limitation that lists TypeScript's errors says a missing `types` entry
  (TS2688) doesn't reach the API, while declarations naming `Buffer` are marked
  because of it.
- A tsconfig missing at a revision (astro 5.12.0) crashes both analyses with a
  raw `ENOENT`, and an empty entry list fails the two analyses differently.

## Review

Joe Feser reviewed the prototype at `110bab9c` with synthetic cases of his own
(thanks to [@joefeser](https://github.com/joefeser) for the review cases). His
first point, that comparing a checked extraction with a syntax-first one reports
differences from the analysis alone (`class B extends A` records `A<B>` checked
and `A` syntax first, so the comparison says "No longer extends `A<B>`"), is
left to the design of recording which analysis produced a revision's facts; the
release note says to compare extractions read the same way. The others are
fixed, each with a fixture in
[`syntax-first-review.ts`](../../packages/sdk/test/typescript-public-api/syntax-first-review.ts)
that failed before, and the comparisons in it run through `api-compatibility`
([test](../../packages/sdk/test/typescript-public-api-syntax-first-comparisons.test.ts)):

- **Predicates and a signature's own type parameters are written as declared.**
  `(x: unknown) => x is User` was written with a `boolean` return and
  `<T = unknown>(sql: string) => …` without its binder, so removing either was
  invisible or `compatible`. The printer now writes type predicates (`asserts`
  included), a function, constructor, call or method signature's own type
  parameters with their constraints, defaults and modifiers, and leaves any type
  literal member it has no rule for (an accessor) to the checker, so the whole
  literal is the checker's rather than an approximation. Read either way,
  removing them is now `unknown`, as checked classifies it
  (`predicates-and-own-type-parameters`,
  `predicate-and-type-parameter-removed`).
- **Uncertainty carries through to the findings that depend on it.** When the
  dependency that supplies `Base` in `interface Box extends Base { ok: number }`
  went missing, `Box`'s inherited `id` was reported removed, as if it had been
  deleted. A class or interface whose bases reach a type that didn't resolve now
  records them (`contract.native.incomplete`), and `api-compatibility` calls a
  member on one side only `unknown` when its container's other side is
  incomplete: "Its container's bases didn't resolve on the other side (`Base`),
  so whether it is there can't be told". Independent evidence stands: in the
  same change, a parameter that became required is still breaking, and removing
  the member from a `Base` that resolves on both sides still breaks
  (`dependency-supplying-a-base-removed`, `inherited-member-removed`). A member
  keyed by a value that didn't resolve (`[key](): void`, `key` a unique symbol
  from a missing dependency) was drawn as a numeric index signature, which code
  using `key` can't call; it is now drawn by its key as written, `[ key ]`, as
  with the dependency installed, and marked (`key-from-a-missing-dependency`); a
  getter keyed so is the property it reads, read-only without a setter. A base
  that is a mapped type whose keys didn't resolve (`{ [K in Names]: string }`)
  is reached through its key constraint and `as` clause, so the declaration is
  marked and incomplete, and the index signature the checker would invent for it
  isn't drawn (`mapped-base-from-a-missing-dependency`).
- **An export's origin is kept apart from its public name.**
  `export {Original as Client} from './missing.js'` keeps the ID `Client` but
  was marked `import("./missing.js").Client`, and changing `Original` or making
  the export type-only changed nothing. Each such export now records where it
  comes from (`contract.native.origins`: the name it asks for, the module, the
  file that names it, the entry point that reaches it, which tells format
  conditions' targets apart, and whether any re-export along the way is
  type-only), for every way an export with its ID reaches it, and is marked with
  what it asks for (`import("./missing.js").Original`). Which entry point
  reports it is decided by its deepest re-export, as its declaration decides
  once it resolves: with `{".": "./src/index.ts", "./*": "./src/*.ts"}`, an
  index re-exporting `Client` from `client.ts`, which re-exports it from a
  module that isn't generated, is reported at `.` alone, before and after
  generating it (`wildcard-re-export-before-generation`). And an export whose
  target didn't resolve is `unknown` whatever changed, never "Changed from a
  `re-export` to a `class`" once its module is generated
  (`generated-behind-a-wildcard`).

`incomplete` and `origins` say nothing on one side only, as `printed` doesn't
([0043](../../.decisions/0043-public-api-fidelity.md)): an extraction from
before they were recorded compares the same as one that records them. They are
left out when empty, and the Engine's one-sided paths, `api-compatibility`'s
changed facts and the `api` renderer all skip them when only one side has them
(`evidence-from-an-older-extraction`).

**Validation.** Every fixture syntax first extracts now lists every entity it
draws (`ids`), the healthy ones beside what didn't resolve included. Replacing
syntax first's result with nothing whenever nothing is marked now fails 20 of
the fixtures, the three unmarked recovery cases among them, where it failed only
`whole-program` before; inventing an unmarked member fails
`unresolved-base-at-a-distance`. The measurement script now also counts entities
whose contract facts differ (`printed` and syntax first's marks left out),
`printed` on one side only (lost or gained, apart from `printed` that differs),
and how `api-compatibility` classifies going from the checked extraction to the
syntax-first one; and it no longer reports a revision absent when its inputs
declare no path (the defaults, or patterns alone).

**Measured again** on this repository's APIs with the working tree's packages
lent (the targets above, plus the state machine library through a wildcard
pattern alone, `{"./*": "packages/machine/src/*.ts"}`, which the script used to
report absent), and on every fixture:

<!-- prettier-ignore -->
| Revision | Checked | Syntax first | Signatures differ | Contracts differ | `printed` differs | `printed` on one side | `api-compatibility`, checked to syntax first |
|---|---|---|---|---|---|---|---|
| self-authoring-sdk, v0.10.0 | 3,159 | 3,159 | 102 | 167 | 0 | 0 | 1 breaking, 30 unknown, 136 compatible |
| self-authoring-sdk, 7d58e59e1 | 2,959 | 2,959 | 97 | 159 | 0 | 0 | 1 breaking, 29 unknown, 129 compatible |
| self-authoring-sdk, 6e27a4412 | 2,605 | 2,605 | 81 | 135 | 0 | 0 | 1 breaking, 28 unknown, 106 compatible |
| machine, 4 revisions | 91 | 91 | 1 | 3 | 0 | 0 | 3 compatible |
| machine through `./*`, 2 revisions | 94 | 94 | 1 | 3 | 0 | 0 | 3 compatible |
| 19 fixtures both extract | 178 | 178 | 84 | 94 | 0 | 0 | 5 breaking, 62 unknown, 29 compatible |

IDs were identical wherever both extracted, and `printed` never differed or went
missing on one side. The SDK at HEAD and v0.12.0 and every revision of the
renderer kit fail checked, as before, and extract syntax first (3,476 and 3,475
entities with 1 marked; 1,143 to 1,832 with 249 to 370 marked). With `--bare`,
checked fails on all 15 revisions and syntax first extracts all 15 (the SDK
2,418 to 3,255 entities with 185 to 224 marked, the state machine library 88, or
91 through the pattern, none marked, and the renderer kit 319 to 459 marked).
What `api-compatibility` reports across the two analyses is Joe's first point:
it compares contracts the two analyses write differently, not changes to the
API. Every breaking finding is a base the checker writes with what it fills in
or qualifies and syntax first writes as the source does: `RendererBoundary` "no
longer extends `Component<BoundaryProps, { … }, any, RendererBoundary>`" (the
SDK's one), `B` "no longer extends `A<B>`", `extends MinifyOptions` and
`extends Options` beside a shadowed name, and `Load`'s default `RouteId | null`
against `import("./shape.js").RouteId | null`. The unknowns are, likewise, a
type parameter's constraint or a parameter's type that the checker expands and
syntax first names, and two declarations syntax first marks where checked
accepts what didn't resolve (#1667's exception, implicit `any`). So a comparison
across the switch is read the same way on both sides, or classified knowing
which analysis read each.

## Ambient types

An ambient types package adds to the globals rather than exporting names:
`@types/node` adds `captureStackTrace`, `prepareStackTrace` and
`stackTraceLimit` to `ErrorConstructor`, so every class that extends `Error` has
them as statics. When it isn't installed, they are simply absent, and no name
anywhere fails to resolve, so nothing was marked: the state machine library's
bare extraction had 88 entities, not 91, and a comparison with an extraction
that had them called the three removed, breaking, which
[0043](../../.decisions/0043-public-api-fidelity.md) rules out. Syntax first now
marks it, as it marks a base that didn't resolve
([`ambient.ts`](../../packages/extractors/typescript-support/src/typescript/ambient.ts),
[`bases.ts`](../../packages/extractors/typescript-support/src/typescript/bases.ts)):

- **What's missing.** For each program, the ambient types it asks for that
  aren't there: its tsconfig's `types` that don't resolve (`TS2688`); without
  `types` or `typeRoots`, the `@types` packages the manifests from its tsconfig
  up to the repository's root declare that TypeScript doesn't find installed
  (TypeScript would include each once installed, and reports nothing when one
  isn't); and its files' `/// <reference types>` and `/// <reference lib>` that
  don't resolve. Each is named as TypeScript asks for it: `types "node"`,
  `lib "dom"`.
- **What it reaches.** While something is missing, a class or interface whose
  bases, through every type they name in turn, reach a global that another file
  can add to (an interface, class, enum, namespace or variable declared in a
  script, a library file or `declare global`, such as `Error` or `PromiseLike`)
  is marked with each missing name where it names that global
  (`contract.native.unresolved`), and records them as incomplete
  (`contract.native.incomplete`). A global type alias (`Readonly`, `Record`) or
  function can't be added to, so it is looked through, as any other alias is; a
  declaration whose bases reach no global isn't marked. Nothing is marked when
  nothing is missing.
- **How it compares.** No rule changes: `api-compatibility` already calls a
  member on one side only `unknown` when its container's other side is
  incomplete, and a modified declaration marked on either side `unknown` unless
  a finding is breaking.

Proved with
[`syntax-first-ambient.ts`](../../packages/sdk/test/typescript-public-api/syntax-first-ambient.ts),
a hand-written package whose `FixtureError extends Error`,
`Failure extends Error`, and `Frozen extends Readonly<Options>` beside
declarations that reach no global, with a hand-written `@types/node` that adds
two statics to `ErrorConstructor`, each read from a checkout that lends nothing
but `typescript`. Each of these failed before the change:

<!-- prettier-ignore -->
| Case | Before | After |
|---|---|---|
| `types: ["node"]`, not installed (`listed-ambient-types-not-installed`) | 22 entities, none marked | 22 entities; `FixtureError` and `Failure` marked `types "node"` |
| `@types/node` in `devDependencies`, not installed (`declared-ambient-types-not-installed`) | 22 entities, none marked (checked extracts the same, unmarked) | The same two marked |
| Compared, installed to not, either way (`listed-` and `declared-ambient-types-go-missing`) | The two statics breaking, removed | `FixtureError`, `Failure` and the two statics `unknown` |
| Compared, not installed on both sides, members removed (`members-removed-without-ambient-types`) | `FixtureError`'s `code` breaking | `code` `unknown` (the package could add it to `Error`); `Options`'s and `Frozen`'s `name` still breaking |

With the package installed, it draws 24 entities and marks none
(`ambient-types-installed`).

**Measured** with `--bare` on this repository's targets at the merge of `main`
(`2641edddc`), and compared with the same revision read with the working tree's
packages lent:

- The state machine library still draws 88 entities bare (91 through the
  pattern), and now marks one: `ExplorationError`, with `types "node"` and
  `types "react"` (both declared, neither installed). Compared with the lent
  extraction's 91, its three statics are `unknown`, and so is the class; nothing
  is breaking. All four revisions measure the same.
- The SDK marks the six classes it exports that extend `Error` (two at earlier
  revisions), and the comparison with the lent extraction calls every one of the
  236 entities only the lent one has `unknown`, their 18 statics included; none
  is removed. Before global aliases were looked through, it also marked 18
  interfaces built from `Readonly<…>` and `Record<…>`, which can't be affected.
- The renderer kit reaches no global, so nothing more is marked.
- Lent, with everything installed, nothing is missing, and no revision or
  fixture is marked for it.

**Still not marked:**

- A missing package that augments a module rather than the globals
  (`declare module "express" { interface Request { … } }`), or a missing
  dependency's own augmentation of another: nothing says which module it would
  have added to.
- Overloads a missing package adds to a member a global already has: the member
  is drawn on both sides, with different signatures, and compared as declared.
- An inferred type that depends on what a missing package declares
  (`setTimeout`'s return type is `NodeJS.Timeout` with `@types/node` and
  `number` with the DOM's alone), where the name still resolves.
- The checked analysis: a manifest's missing `@types` isn't an error to it, so
  it extracts without the statics and without a mark, as it always has.

The marks are deliberately broad in one way: every missing package is named on
every declaration that reaches a global, whether or not it adds to that global
(`types "react"` on `ExplorationError`), since what a package that isn't there
adds can't be read.

## What we lose

- **Inferred types in code that doesn't type-check** print as `<unresolved>` and
  are marked. The checked analysis failed instead; when the code type-checks,
  the inferred type is the same as today.
- **Type errors aren't reported.** A declaration with a type error extracts as
  declared, as TypeScript's own declaration emit publishes it. Nothing is listed
  for errors in function bodies.
- **What an unresolved name stands for isn't seen.** When both sides mark `Hono`
  and write it the same way, a change inside `Hono` shows nowhere. That is the
  limitation #1667 already states for its case; the limitation names the types.
- **What ambient types that aren't installed add** isn't drawn: without
  `@types/node`, Node's `Error.captureStackTrace` isn't a static of a class that
  extends `Error`, so the state machine library's bare extraction has 88
  entities, not 91. The class is marked with what's missing (`types "node"`) and
  records it as incomplete, so a comparison calls the three `unknown`, never
  removed (see [Ambient types](#ambient-types), which lists what is still
  unmarked: a module augmentation, overloads on an existing member, an inferred
  type).
- **Members inherited from an unresolved base** aren't drawn; the class is
  marked, and records the bases (`contract.native.incomplete`), so a comparison
  calls a member on one side only `unknown` rather than removed or added (see
  [Review](#review)).
- **Classification.** In `api-compatibility`, a modified declaration marked on
  either side is `unknown` unless a finding is breaking. Today the extraction
  would have failed, so this replaces no result; but a repository that moves
  from unmarked to marked (a dependency stopped being installed) sees `unknown`
  on each marked declaration, by design. An export whose target didn't resolve
  is `unknown` whatever changed, and a member added or removed where its
  container's other side has bases that didn't resolve is `unknown`; any other
  added or removed declaration is classified as before (additive, breaking),
  whatever its marks.

## Migration

- **IDs don't change.** On every revision measured, both analyses drew the same
  IDs, so no entity is re-keyed.
- **Some signatures change once**: 3.2% of the SDK's, mostly shorter. A
  comparison across the extractor version that switches shows them modified,
  attributed to the version change, as
  [0048](../../.decisions/0048-deprecation-optional-before-1-0.md) says of any
  extractor's version change; their contracts are unchanged, so
  `api-compatibility` calls them "only the presentation of the signature
  changed", `compatible`. The alternative, keeping the checker's text where the
  types resolve, would keep group 2a's bugs, and isn't recommended.
- **`printed` is unaffected**, and 0043's one-sided rule already covers it.
- **The mark is not one-sided.** Unlike `printed`, `contract.native.unresolved`
  on one side only is a real difference (a type resolved on one side and not the
  other) and classifies `unknown`. Extractions from before the switch have no
  marks because they either succeeded with every type resolved or failed. The
  evidence beside it, `contract.native.incomplete` and `.origins`, is one-sided,
  as `printed` is: an extraction from before it was recorded compares the same.
- **Rollout, readers first** (the first sketch; the
  [adoption plan](#adoption-plan) below replaces it):
  1. The `api-compatibility` rule, and the renderer showing a marked declaration
     as such (not prototyped).
  2. Syntax first as an option (`ANALYSIS.syntaxFirst`, as prototyped), and a
     definition input to select it, so it can be tried per projection.
  3. Promote the mark to a shared contract fact, `unresolved`, readers first
     (the Engine and comparator before any extractor writes it), if other
     `*-public-api` extractors want it.
  4. Make syntax first the default, and remove the checked analysis's exceptions
     (#1667's, the implicit-any rules) with the checked analysis itself, or keep
     it as an option for teams that want an extraction to fail on any type
     error.

## Adoption plan

Seven measurements of eight repositories found no ID differences between the
analyses, no `printed` differences, and every defect they found is fixed with a
fixture. With dependencies installed, syntax first now takes at most checked's
time everywhere measured (0.80× on vite, 0.93× to 0.98× on excalidraw); without
them it extracts where checked fails. This is how it would ship, if adopted. It
replaces the rollout sketched under Migration.

**What changes in `typescript-public-api`.**

- Exports, declarations and members are read from the syntax; a type a
  declaration writes is written as written, and the checker gives only what
  syntax can't (inferred types, what a re-export or alias resolves to).
- A type that doesn't resolve marks the declaration that uses it
  (`contract.native.unresolved`) with a limitation, instead of failing the
  extraction. Only an entry point that can't be found or parsed fails it.
- Signatures change once, mostly shorter, as written: 4% to 13% of a
  repository's entities. IDs and `printed` don't change.
- `api-compatibility` classifies a modified declaration marked on either side as
  `unknown`, unless a finding is breaking.
- The extractor's version changes, so a comparison across it attributes the
  changed signatures to the version
  ([0048](../../.decisions/0048-deprecation-optional-before-1-0.md)).

**How it's gated.** Three pull requests, readers first:

1. The `api-compatibility` rule for `unresolved`, and the `api` renderer showing
   a marked declaration as one whose types the extraction couldn't read. No
   extractor changes, so no output changes.
2. Syntax first behind a definition input, `inputs.analysis`: `"checked"`, the
   default, or `"syntax-first"`, with its fixtures and the measurement script.
   Output changes only for a projection that opts in. A release goes out with it
   opt-in, so teams can try it on their own repositories.
3. In a later release, `"syntax-first"` becomes the default; `"checked"` keeps
   today's behavior. A decision record goes with it, in `.decisions/`, on the
   principle (syntax first, failures local) and the decisions it touches (0017's
   "an honest `unknown`", 0043's one-sided rules).

The shared improvements the measurements produced are already on `main` and help
the checked analysis too: the expansion memory
([#1743](https://github.com/githubnext/projections/pull/1743),
[#1786](https://github.com/githubnext/projections/pull/1786)).

**What the release note says** (the third pull request, `behaviour-changes`):

> - **`typescript-public-api` reads the public API from its syntax and no longer
>   fails on types it can't resolve** (#…). A declaration whose types the
>   extraction couldn't read, because a dependency isn't installed, code isn't
>   generated or the code doesn't type-check, is marked
>   (`contract.native.unresolved`) and listed in the extraction's limitations,
>   and `api-compatibility` classifies a change to it as `unknown`; the
>   extraction fails only when an entry point can't be found or parsed. Types
>   are written as the source writes them, so the first comparison across this
>   upgrade shows some signatures modified, attributed to the extractor's new
>   version; their contracts and IDs are unchanged. To keep failing on any type
>   error, set `inputs.analysis` to `"checked"`.

**What happens to `checked`.** It stays, as the input's other value: for a team
that wants an extraction to fail when its API doesn't type-check, which is the
open question below. It keeps its behavior, including its exceptions (#1667's
ignored optional peer and the implicit-`any` rules); they don't grow further,
since a case one would have covered is a mark under syntax first. Whether to
remove it is decided later, from how many projections set it, and per 0048 needs
no deprecation period before 1.0.

## Open questions

- **Ambient types.** Marked, not failed (see [Ambient types](#ambient-types)):
  every class or interface whose bases reach a global is marked while something
  ambient is missing. Should the mark be narrower when a package's own
  declarations are known elsewhere (a lockfile, a previous extraction), and
  should a missing package that augments modules (`declare module "…"`) mark
  every declaration that reaches an interface it could merge with? And should
  the checked analysis, which extracts without the statics when a manifest's
  `@types` isn't installed, mark it too?
- **Should type errors in declarations still be visible?** A team may want an
  extraction to fail when the API doesn't type-check, as a check. Options: keep
  the checked analysis as an input, or record a declaration's own errors (not
  its body's) as a fact.
- **As written or canonical?** The prototype writes unions in text order and
  arrays as `Array<T>` so spelling doesn't show as a change, but keeps alias
  names and computed types as written. Should it also expand an alias the source
  names when the alias isn't exported? Today it does, while short.
- **A named stage for the failure policy.** Today judging is fixed after the
  stages. Should it be a stage (`typescript-public-api/judge`), so a team can
  replace syntax first's policy with its own (fail on any mark, say)?
- **How should the `api` renderer show a mark?** The standing rule is that a
  modified item shows what changed in it; a marked item should also say which of
  its types the extraction couldn't read.
- **Generic annotations.** The prototype leaves any annotation that depends on a
  type parameter to the checker, which is correct for inherited members of
  instantiated generics but keeps the checker's text for a generic function's
  own signature. Narrowing that to inherited members is the next step.
