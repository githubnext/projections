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
  (measured below); some signature text changes, and some contract facts can
  differ, which a comparison across the analyses can call `unknown`. Where they
  aren't, it gives a partial extraction in which a declaration it couldn't read
  is marked, and `api-compatibility` normally classifies a change to one
  `unknown`. That is the honest `unknown` 0017 prefers to a confident silence.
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
  not); `contract.printed` is untouched. That is why the principle lists
  conflicting IDs among what still fails extraction. A type that didn't resolve
  is a new way for a change to be invisible: the mark and its comparator rule
  exist so it isn't silent.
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
   listed in a limitation, which gives a count and up to five examples. It
   doesn't fail the extraction.
5. **Unresolved types no longer fail extraction.** A missing or unparseable
   entry point, two declarations that would share an ID (0043), and setup
   failures (no TypeScript, invalid inputs or configuration) still can.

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
- **Judged locally.** Unresolved types and type errors don't fail the
  extraction; a missing or unparseable entry point, conflicting IDs and setup
  failures still can. A declaration in another file that doesn't parse is
  marked; every mark, and every remaining compiler error, is a limitation and a
  warning
  ([`syntax-first.ts`](../../packages/sdk/src/extractors/typescript-public-api/syntax-first.ts)).
- **Compatibility.** `api-compatibility` gains one rule, `unresolved`: when
  either side of a modified declaration is marked, a break the declaration's own
  syntax decides stands and anything else normally becomes `unknown`, "Types it
  uses didn't resolve (…), so the rules can't tell what changed"
  ([comparator](../../packages/comparators/api-compatibility/api-compatibility.comparator.yaml),
  with a test case). The rules that came with the review (below) refine it.
- **What isn't there, in either analysis.** Ambient types and modules a program
  asks for that aren't there are recorded, with what each declaration reaches
  that they could add to (see [Ambient types](#ambient-types)).
- **Which analysis read it.** A syntax-first extraction says so
  (`metadata.analysisMode`), and a comparison of revisions read differently
  calls a modified declaration `unknown` unless every finding is compatible.
- **What a type is read from.** Where something didn't resolve or isn't there,
  each declaration's closure (the package's own declarations its type is read
  from, through aliases, re-exports, a generic alias's arguments and, where its
  type is inferred, initializers; and the dependency declarations those name) is
  walked
  ([`closure.ts`](../../packages/extractors/typescript-support/src/typescript/closure.ts),
  [the SDK's `closures.ts`](../../packages/sdk/src/extractors/typescript-public-api/closures.ts)).
  Syntax first, the declaration is marked with what didn't resolve anywhere in
  it, `<computed>` when its shape is a type the checker computes from that, and
  records a digest of the closure's source (`contract.native.readFrom`), so a
  change to what it reads is a change even when it prints the same.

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
nothing installed: vite, astro, NestJS (two packages), hono, a React component
library, zod, excalidraw and SvelteKit. Where both analyses extracted (48 runs),
the IDs were identical every time and `contract.printed` never differed.
Signatures differed for 4.8% to 13.1% of entities (zod the most), mostly
shorter: a name the source writes for its expansion, such as `keyof Plugin` for
a 60-member union or `ErrorHttpStatusCode` for a union of enum members. Syntax
first extracted every revision of vite, astro, NestJS, hono, the component
library, zod and SvelteKit (from its source entry points) in both modes. Without
dependencies the checked analysis extracted only zod, which has none.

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
| An interface whose base resolves but is built from one that didn't lost its members unmarked (the component library: 308 members) | Marked with every unresolved type its bases reach, at any distance | `unresolved-base-at-a-distance` |
| A base that didn't resolve invented `[key: string \| number \| symbol]` index signatures (21 entities in the component library) | Not drawn | same |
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
first point was that comparing a checked extraction with a syntax-first one
reported differences from the analysis alone: in the prototype then,
`class B extends A` recorded `A<B>` checked and `A` syntax first, so the
comparison said "No longer extends `A<B>`". It is fixed: a base that resolves is
now recorded as the checker gives it in both analyses, so only its presentation
differs, and an extraction records which analysis read it
(`metadata.analysisMode`), so across analyses a modified declaration is
`unknown` unless every finding is compatible; a removal can still break. The
others are fixed, each with a fixture in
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
  incomplete: "What its container is made of didn't resolve on the other side
  (`Base`), so whether it is there can't be told". Independent evidence stands:
  in the same change, a parameter that became required is still breaking, and
  removing the member from a `Base` that resolves on both sides still breaks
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
91 through the pattern, none marked, and the renderer kit 319 to 459 marked). At
the time, what `api-compatibility` reported across the two analyses was Joe's
first point: it compared contracts the two analyses wrote differently, not
changes to the API. Every breaking finding was a base the checker writes with
what it fills in or qualifies and syntax first writes as the source does:
`RendererBoundary` "no longer extends
`Component<BoundaryProps, { … }, any, RendererBoundary>`" (the SDK's one), `B`
"no longer extends `A<B>`", `extends MinifyOptions` and `extends Options` beside
a shadowed name, and `Load`'s default `RouteId | null` against
`import("./shape.js").RouteId | null`. The unknowns are, likewise, a type
parameter's constraint or a parameter's type that the checker expands and syntax
first names, and two declarations syntax first marks where checked accepts what
didn't resolve (#1667's exception, implicit `any`). Both have since changed: a
base that resolves is recorded as the checker gives it in both analyses, and a
comparison knows which analysis read each side (below).

**Measured again after the known cases below were fixed**, the same way:

<!-- prettier-ignore -->
| Revision | Checked | Syntax first | `api-compatibility`, checked to syntax first | Time, syntax first to checked |
|---|---|---|---|---|
| self-authoring-sdk, v0.10.0 | 3,159 | 3,159 (786 marked) | 791 unknown, 38 compatible | 1.04× |
| self-authoring-sdk, 7d58e59e1 | 2,959 | 2,959 (745 marked) | 749 unknown, 36 compatible | 0.98× |
| self-authoring-sdk, 6e27a4412 | 2,605 | 2,605 (661 marked) | 665 unknown, 28 compatible | 1.37× |
| machine, 4 revisions, and through `./*`, 2 | 91, 94 | 91, 94 | 3 compatible | 0.90× to 1.09× |
| 24 fixtures both extract | 273 | 273 | 61 unknown, 51 compatible | |

Times are from a busy machine (an earlier run gave 0.97× to 1.10× on the same
SDK revisions). IDs and `printed` still never differ. Nothing is breaking across
the analyses: a base that resolves is recorded as the checker gives it in both,
so it compares `compatible` (`read-by-different-analyses`), and other contract
differences are `unknown` now that a comparison knows which analysis read each
side. The SDK's marks are the cost of the both-sides rules in this setup: the
renderer kit imports the state machine library, which the lent checkout doesn't
resolve for it, so every declaration whose type is inferred is marked with it (3
are marked when modules imported only by dependencies, and not by the package,
are the only ones missing). The SDK at HEAD and v0.12.0 and the renderer kit
still fail checked and extract syntax first, the kit in 0.9× to 1.5× checked's
time to fail. With `--bare`, checked fails on all 15 revisions and syntax first
extracts all 15; the state machine library marks 9 declarations whose types are
inferred, as its own files import `react`, which isn't there.

### Every known problem case

Before deciding on syntax first, every case found so far where it could give a
wrong verdict (a false break, a false compatible or additive, or a change
missed) is listed here, with what settles it. "Fixed" means a hand-written
fixture
([`syntax-first-hunt.ts`](../../packages/sdk/test/typescript-public-api/syntax-first-hunt.ts),
[`syntax-first-review.ts`](../../packages/sdk/test/typescript-public-api/syntax-first-review.ts),
[`syntax-first-ambient.ts`](../../packages/sdk/test/typescript-public-api/syntax-first-ambient.ts))
compares through `api-compatibility` and gives what checked gives with
everything installed, or `unknown`; it failed before the fix. Of 91 comparison
tests across the suite, 79 failed when run against `afae7bb7`, before these
fixes; the 12 that passed cover cases fixed before it. All 140 syntax-first
tests pass at `e6101184`. `unknown` is never a wrong verdict: it says the rules
can't tell, and names why.

**Joe Feser's review** (thanks to [@joefeser](https://github.com/joefeser), who
found these with cases of his own):

<!-- prettier-ignore -->
| Case | Status |
|---|---|
| Comparing a checked extraction with a syntax-first one reported what the analyses wrote differently (in the prototype, a base `A<B>` against `A`) | Fixed: a resolved base is recorded as the checker gives it in both analyses, a syntax-first extraction records `metadata.analysisMode`, and across analyses a modified declaration is `unknown` unless every finding is compatible (`read-by-different-analyses`) |
| Predicates and a signature's own type parameters were dropped | Fixed (`predicates-and-own-type-parameters`, `predicate-and-type-parameter-removed`) |
| An inherited member was reported removed when the base's dependency went missing | Fixed: `contract.native.incomplete` (`dependency-supplying-a-base-removed`, `inherited-member-removed`, `key-from-a-missing-dependency`, `mapped-base-from-a-missing-dependency`) |
| An export's origin was confused with its public name | Fixed: `contract.native.origins` (`requested-name-changed`, `type-only-re-export`, `renamed-re-export-from-a-missing-module`) |
| Recovery fixtures didn't assert their whole ID set | Fixed: every fixture lists every entity it draws (`ids`) |
| The measurement didn't count contract and comparator differences, and called default and pattern-only targets absent | Fixed in the measurement script |
| `typeRoots: ["./node_modules/@types"]`: removing an installed `@types` package reported its static's removal breaking | Fixed: explicit roots that include a `node_modules/@types` count (`rooted-ambient-types-go-missing`) |
| `@types/demo__extensions` was looked for as `@demo/extensions`, so a real removal came out `unknown` | Fixed: compared by the directive TypeScript encodes (`member-removed-beside-a-scoped-ambient-types-package`, `scoped-ambient-types-installed`, `scoped-ambient-types-go-missing`) |

**Code review comments on the pull request**: a `replace` that only replaced the
first `*` (CodeQL, twice), a mapped base whose keys didn't resolve, accessors
with keys that didn't resolve, and the scoped `@types` spelling, all fixed, the
last three with the fixtures above; and, on later changes, an origin without a
module, an exact `imports` key beside a wildcard, `baseUrl` before
`pathsBasePath`, a key written `[ key ]`, a name nothing declares in an inferred
return while nothing else is unresolved, and a star reached from two format
targets, each fixed with a fixture that failed before
(`REVIEW_HUNT_COMPARISONS`, and a rules test for the first).

**Ambient types the first fix left unmarked**: a module augmentation, an
overload added to an existing member, a type inferred from a missing package,
and the checked analysis. All fixed (`augmenting-module-goes-missing`,
`overload-on-a-global-member-goes-missing`,
`inferred-type-from-an-ambient-overload`, `declared-ambient-types-go-missing`
read either way); see [Ambient types](#ambient-types).

**Sweeps.** Reading 60 hand-written changes both ways with everything installed
gave the same verdict wherever checked extracted; it failed on one, a
declaration with a type error (see [What we lose](#what-we-lose)). A later rerun
of that set on the final code found no wrong verdict in the 58 cases both
analyses could compare. Reading them with a dependency taken away found three
false breaks, all fixed: a class behind a re-export, behind `export *`, and a
base named through a namespace import
(`dependency-behind-a-re-export-goes-missing`,
`dependency-behind-a-star-export-goes-missing`,
`base-through-a-namespace-import-goes-missing`). Measuring the SDK found a crash
the fixes themselves had introduced, on a namespace import (`typeof ns`) in
either analysis, and an absolute path written for a module outside the
repository; both fixed (`namespace-import-of-an-augmented-module`, and the
typescript-support golden for a module named by an absolute path).

**Cases hunted for deliberately**: synthetic packages built to make syntax first
give a wrong verdict, with a dependency, an ambient types package or a generated
module missing before, after or on both sides. Each has a fixture named after
it:

<!-- prettier-ignore -->
| Group | Cases | Fixtures |
|---|---|---|
| 1 | The same annotation text over a changed type; a conditional over a name that didn't resolve; a default spelled out taken for a lost base; a callable annotation, a constructor and private member, a base through an import type or value, a base's argument, a literal key, `export =`, a re-exported interface's augmentation, local and import-type augmentations, inferred parameters, wildcard reporters, all going missing; a default through an alias, an import renamed under the same local name, a default export, a star becoming type-only, a JSDoc import type and another overload, all changing invisibly | `HUNT_COMPARISONS` (21) and `one-format-target-not-generated` |
| 2 | Conditionals through an interface or a default; inference from an overload missing on both sides; a private base installed again; a computed default; an inherited key; annotations, a value base, a constructor's default and a function's overloads an augmentation reaches; a generated augmentation through a `paths` alias; the same spelling in two directories; declarations removed, JavaScript kept; `export =` of a named import; a return of an alias of `void`; a local barrel; members and overloads read from a changed import; spaces inside a literal; a resolved format target after an unresolved one; a star reached at runtime and as a type; a star becoming a named re-export | `SECOND_HUNT_COMPARISONS` (19) |
| 3 | A generic alias computing from its argument; an installed dependency's member naming a type from one that isn't; a type computed from `keyof Error`, and a member `Error` may declare, with the augmentation missing on both sides; a computed callable's parameters; an overload a generated module adds to the package's own function; inherited constructors and signatures; a shorthand property; `export =` forwarding another namespace or another import; a named re-export through a changed star barrel; the same star spelling in another directory | `THIRD_HUNT_COMPARISONS` (11) |
| 4 | An inferred return passing what didn't resolve to an overloaded function; a plugin imported for its `install` that augments another package; a computation through an alias of `Error`; nested indexed access through interfaces; a named barrel before a changed star barrel; a default export, a constant and a type reading through one; two barrels with the same star spelling; a missing module remapped by `paths` or by the manifest's `imports` | `FOURTH_HUNT_COMPARISONS` (9) |
| 5 | A plugin re-exported by an installed package; a function an overloaded factory returns; a remap behind a `paths` fallback, a broader pattern or another condition; an augmentation that adds a whole export behind `export *`; `export =` through a forwarding module | `FIFTH_HUNT_COMPARISONS` (6) |

What fixed them, beyond each case: a declaration's closure (see
[the prototype](#the-prototype)), which looks through whatever a computation
reads and into the bodies a type is inferred from, and whose marks and digest
cover it, including where a module that isn't there would resolve; breaking
findings on a marked declaration standing only for what its own syntax decides
(a parameter required or removed, a modifier), and none where its type is
computed or inferred; a member added or removed where its container reaches what
a missing ambient declaration could add to being `unknown`; a declaration an
augmentation adds recording so; and an export whose target didn't resolve being
`unknown` when the same unread module could explain it.

Several later cases involved something missing on both sides while the source
changes in a way that interacts with it. How often that happens on real revision
pairs isn't measured yet (see [Open questions](#open-questions)).

**Not blockers**, each for a reason:

- **[#1790](https://github.com/githubnext/projections/issues/1790)'s
  `stripInternal` cases** give the same verdict read either way (checked on each
  repro), so they're the built-in's, not syntax first's; #1790 and
  [#1822](https://github.com/githubnext/projections/pull/1822) track them.
- **A dependency that's missing on both sides changes inside.** Neither side can
  read it, checked can't extract at all, and every declaration that uses it is
  marked on both sides, with the names in the limitations, so the gap is stated,
  not silent. A change to the package's own source that reads it is seen
  (`readFrom`).
- **A namespace import an augmentation adds to** (`typeof web`): both analyses
  write it by its module, so neither sees the augmentation; syntax first agrees
  with checked (`namespace-import-of-an-augmented-module`).
- **Ambient declarations nothing says are missing.** A `@types` package another
  package's manifest declares and the package manager hoists, or a generated
  `.d.ts` only an `include` glob picks up, can be absent with nothing asking for
  it, so nothing is recorded and what it added reads as removed. The checked
  analysis gives the same wrong verdict in the same checkout, so switching
  analyses changes nothing here; declaring the package in the manifest, or
  referencing the file, records it.
- **Conservative `unknown`s.** Reformatting a marked declaration, or anything
  else in its closure, is `unknown`, as the digest changes; a member removed
  from a class that reaches `Error` while `@types/node` is missing on both sides
  is `unknown`, as `@types/node` could declare it; and a module newly imported
  that reaches an optional peer makes the missing sets differ. Each says why,
  and installing what's missing gives the definite verdict.

## Ambient types

An ambient types package adds to what's already declared rather than exporting
names: `@types/node` adds `captureStackTrace`, `prepareStackTrace` and
`stackTraceLimit` to `ErrorConstructor`, so every class that extends `Error` has
them as statics. A module can do the same to a dependency's types
(`declare module "express" { interface Request { session: … } }`). When the
package or module isn't there, what it adds is simply absent, and no name
anywhere fails to resolve, so nothing was marked: the state machine library's
bare extraction had 88 entities, not 91, and a comparison with an extraction
that had them called the three removed, breaking, which
[0043](../../.decisions/0043-public-api-fidelity.md) rules out. The same goes
for an overload it adds to a member a global already has, and a type the checker
infers from one. The checked analysis loses them the same way when a manifest's
`@types` package isn't installed, which TypeScript doesn't report.

Both analyses now record it
([`ambient.ts`](../../packages/extractors/typescript-support/src/typescript/ambient.ts),
[`bases.ts`](../../packages/extractors/typescript-support/src/typescript/bases.ts),
[the SDK's `ambient.ts`](../../packages/sdk/src/extractors/typescript-public-api/ambient.ts)):

- **What's missing** (`metadata.missingAmbient`). For each program, what it asks
  for that isn't there and could add to a global or a dependency's declarations,
  named as TypeScript asks for it:
  - its tsconfig's `types` that don't resolve (`types "node"`, `TS2688`);
  - without `types`, the `@types` packages the manifests from its tsconfig up to
    the repository's root declare that TypeScript doesn't find installed, by the
    directive TypeScript would include each as (`@types/scope__name` is
    `scope__name`), under the default type roots, or under explicit `typeRoots`
    when one of them is a `node_modules/@types` a package manager installs it
    in;
  - its files' `/// <reference types>`, `/// <reference lib>` and
    `/// <reference path>`, and its root files, that aren't there (`lib "dom"`,
    `path "src/env.d.ts"`);
  - the modules its files import that don't resolve, which may augment others
    (`import("express-session")`), but not JavaScript without declarations,
    which declares nothing ambient; one only dependencies import for its names
    is an optional peer (`peer "sass"`), which declares its own types rather
    than adding to others'.
- **What could be added to** (`contract.native.ambient`). While something is
  missing, a declaration records what it reaches that another file can add to:
  for a class, interface or alias, every type its bases name, through every type
  they name in turn, that is declared in the global scope (a script, a library
  file, `declare global`), in a dependency, or in a `declare module "…"`, and
  that declarations merge into (an interface, class, enum, namespace, or a
  variable, whose type may be one), such as `Error`, `PromiseLike` or a
  dependency's `Request`; a base computed by an expression
  (`extends mixin(Base)`) as `<expression>`; and, for any export or member whose
  type is inferred rather than written, `<inferred>`. A global type alias
  (`Readonly`, `Record`) can't be added to, so it's looked through, as any other
  alias is. Nothing is recorded while nothing is missing, so an extraction with
  everything installed is unchanged, except on a declaration an augmentation
  itself adds (`declare module "web" { function extra(): void }`), which records
  its own name; and the fact says nothing on one side only (the Engine's
  one-sided paths and the `api` renderer skip it).
- **How it compares.** Where both sides miss the same, what's missing would add
  the same to both, so a change is mostly the source's and is classified as
  ever, with two exceptions: a member added to or removed from a container that
  reaches what's missing (anything but an optional peer) could add to is
  `unknown`, as that may declare it too ("Its container reaches what ambient
  types or modules that aren't there (…) could add to, which may declare it
  too"); and, syntax first, a declaration whose type is inferred, or computed
  from what could be added to (`"extra" extends keyof Error ? 1 : 2`), is marked
  with what's missing, as the checker's answer may not be the one it would give
  with it. Where they differ, `api-compatibility` calls any change to a
  declaration that records what it reaches, or whose container does on either
  side, `unknown`: "It reaches what ambient types or modules missing on one side
  only (…) could add to, so the rules can't tell its change from theirs", with a
  notice naming what differs. This replaces the first version, which marked such
  declarations `unresolved` and `incomplete`: that called a member really
  removed `unknown` even when the same package was missing on both sides, and
  missed module augmentations, overloads, inferred types and the checked
  analysis.

Proved with
[`syntax-first-ambient.ts`](../../packages/sdk/test/typescript-public-api/syntax-first-ambient.ts):
hand-written packages, ambient packages and augmenting modules, each read from a
checkout that lends nothing but `typescript`. Each comparison failed before (the
first five on Joe Feser's cases at `afae7bb7`, below):

<!-- prettier-ignore -->
| Case | Before | After |
|---|---|---|
| `types: ["node"]` stops being installed (`listed-ambient-types-go-missing`) | The two statics breaking (at `2641edddc`) | `unknown` |
| A manifest's `@types/node` stops being installed, read either way (`declared-ambient-types-go-missing`) | Breaking; checked unmarked | `unknown` in both analyses |
| `typeRoots: ["./node_modules/@types"]` (`rooted-ambient-types-go-missing`) | Breaking: explicit roots were skipped | `unknown` |
| `typeRoots: ["./types"]`, the package declared but outside them (`ambient-types-outside-the-type-roots`) | | Nothing missing: TypeScript wouldn't include it |
| A scoped `@types/fixture__errors`, installed on both sides, a member removed (`member-removed-beside-a-scoped-ambient-types-package`) | `unknown`: looked for as `@fixture/errors`, so taken for missing | Breaking |
| The scoped package stops being installed (`scoped-ambient-types-go-missing`) | | `unknown` |
| Missing on both sides, members removed (`members-removed-without-ambient-types`) | | `Options`'s and `Frozen`'s `name` breaking; `FixtureError`'s `code` `unknown`, as `@types/node` could declare it on `Error` |
| A module augmenting a dependency's `Request` stops being installed (`augmenting-module-goes-missing`) | `session` breaking | `unknown` |
| An overload on `PromiseLike`'s `then` goes missing (`overload-on-a-global-member-goes-missing`) | `then` changed | `unknown` |
| A global function's overload a call infers from goes missing (`inferred-type-from-an-ambient-overload`) | `parse` changed | `unknown` |

With everything installed nothing is recorded (`ambient-types-installed`,
`scoped-ambient-types-installed`), and the fixtures that miss a module record it
and nothing else.

**Measured** on this repository with the working tree's packages lent and with
`typescript` alone (`--bare`), syntax first; checked fails on both bare:

<!-- prettier-ignore -->
| Target, HEAD | Lent | Bare | Missing, bare | Recording `ambient`, bare | Lent to bare, and back |
|---|---|---|---|---|---|
| The state machine library | 91 | 88 | 3 (`types "node"`, `types "react"`, `import("react")`) | 17 | 12 changes, all `unknown` |
| `self-authoring-sdk` | 3,560 | 3,324 | 22 | 1,042 | 978 changes, all `unknown` |

The state machine library's three statics (`ExplorationError`'s
`captureStackTrace`, `prepareStackTrace` and `stackTraceLimit`) are on one side
only, and `ExplorationError` records `ambient: ["Error"]`, so the comparison
calls them `unknown`, either way round, not removed. In the SDK, none of the 236
entities only the lent extraction has, and none of the 978 changes, is reported
removed, added or breaking.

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
  A change to the package's own source that a marked declaration reads is seen
  (`contract.native.readFrom`), and is `unknown`.
- **Definite verdicts become `unknown`** wherever what's missing could explain
  them, including a reformatted marked declaration. Every one says why; none of
  [the known cases](#every-known-problem-case) gives a wrong verdict.
- **What ambient types or modules that aren't there add** isn't drawn: without
  `@types/node`, Node's `Error.captureStackTrace` isn't a static of a class that
  extends `Error`, so the state machine library's bare extraction has 88
  entities, not 91. The extraction records what's missing, and each declaration
  what it reaches that those could add to, so a comparison with a revision
  missing something else calls a change to it `unknown`, never removed, and a
  member added or removed beside what's missing on both sides is `unknown` too
  (see [Ambient types](#ambient-types)). The checked analysis loses them the
  same way when a manifest's `@types` package isn't installed, and now records
  it the same way.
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
  container's other side has bases that didn't resolve, or where its container
  reaches what a missing ambient declaration could add to, is `unknown`; any
  other added or removed declaration is classified as before (additive,
  breaking), whatever its marks. On a marked declaration, only a break its own
  syntax decides stands (a parameter required or removed, a modifier), and none
  where its type is computed (`<computed>`).

## Migration

- **IDs don't change.** On every revision measured, both analyses drew the same
  IDs, so no entity is re-keyed.
- **Some signatures change once**: 3.2% of the SDK's, mostly shorter. A
  comparison across the extractor version that switches shows them modified,
  attributed to the version change, as
  [0048](../../.decisions/0048-deprecation-optional-before-1-0.md) says of any
  extractor's version change. Where only the presentation differs,
  `api-compatibility` calls them "only the presentation of the signature
  changed", `compatible`. Contract facts can differ too, and contract
  differences can produce `unknown`. The alternative, keeping the checker's text
  where the types resolve, would keep group 2a's bugs, and isn't recommended.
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
fixture. With dependencies installed, syntax first took at most checked's time
everywhere measured (0.80× on vite, 0.93× to 0.98× on excalidraw), before the
closures that fix the known cases, which take it to between 0.97× and 1.10× on
this repository's SDK in a quiet run. Without dependencies, it extracts where
checked fails. This is how it would ship, if adopted. It replaces the rollout
sketched under Migration.

**What changes in `typescript-public-api`.**

- Exports, declarations and members are read from the syntax; a type a
  declaration writes is written as written, and the checker gives only what
  syntax can't (inferred types, what a re-export or alias resolves to).
- A type that doesn't resolve marks the declaration that uses it
  (`contract.native.unresolved`) with a limitation, instead of failing the
  extraction. A missing or unparseable entry point, conflicting IDs and setup
  failures still can.
- Signatures change once, mostly shorter, as written: in the eight-repository
  sample, 4.8% to 13.1% of entities. IDs and `printed` don't change.
- `api-compatibility` normally classifies a modified declaration marked on
  either side as `unknown`; a break its own syntax decides still stands, except
  where its type is computed or inferred. Additions and removals keep their
  usual verdicts unless what's missing could explain them.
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
>   and `api-compatibility` normally classifies a change to it as `unknown`. A
>   missing or unparseable entry point, conflicting IDs and setup failures still
>   fail the extraction. Types are written as the source writes them, so the
>   first comparison across this upgrade shows some signatures modified,
>   attributed to the extractor's new version; IDs don't change, and contract
>   differences can produce `unknown`. To retain the checked analysis's existing
>   failure policy, set `inputs.analysis` to `"checked"`.

**What happens to `checked`.** It stays, as the input's other value: for a team
that wants an extraction to fail when its API doesn't type-check, which is the
open question below. It keeps its behavior, including its exceptions (#1667's
ignored optional peer and the implicit-`any` rules); they don't grow further,
since a case one would have covered is a mark under syntax first. Whether to
remove it is decided later, from how many projections set it, and per 0048 needs
no deprecation period before 1.0.

## Open questions

- **Ambient types.** Recorded in both analyses, and compared `unknown` where
  they could explain a change (see [Ambient types](#ambient-types)). Could it be
  narrower when a package's declarations are known elsewhere (a lockfile, a
  previous extraction), so a member removed beside a missing `@types/node` is
  breaking again when `@types/node` is known not to declare it?
- **Are there more cases?** Each deliberate hunt found fewer, narrower cases
  than the last, and every one found has a fixture. Before the default changes,
  the measurement should run on real revision pairs from public repositories:
  checked with everything installed as the reference, and syntax first
  installed, bare on both sides and bare on one, counting wrong definite
  verdicts apart from `unknown`s and failures. The fixtures stay the place to
  add a case anyone finds.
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
