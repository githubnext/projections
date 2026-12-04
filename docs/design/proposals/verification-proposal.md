# Proposal: structural verification

Status: **proposal**. Nothing here is implemented yet. This document lays out
the premise, boundaries and phased plan for letting teams write rules over
extractions and have the projection step enforce them. It absorbs the shelved
[assertions proposal](assertions-proposal.md).

An extraction is a deterministic, schema-typed model of a system at a single
revision, so you can do more than look at it. You can write rules about it:

- "`@acme/ui` never depends on `@acme/db`, directly or transitively."
- "Every scoped service in `payments` is resolved through an interface."
- "No package in the web tier depends on a storage package except through
  `@acme/data-access`."
- "Every Tetragon policy in enforcing mode has an `owner` label."

Each rule is true or false of one revision, whether or not a pull request
touched the files involved.

## Structural verification

**Structural verification** is checking the shape a system assembles into. It
sits beside the two disciplines teams already know:

- **Empirical verification** (tests) runs code and observes what it does.
- **Formal verification** (proofs) shows mathematically that code meets a
  specification.
- **Structural verification** inspects a model of what the system is made of and
  how the parts connect, and judges that model against rules.

The term is borrowed from chip design, where design rule checks and
layout-versus-schematic comparisons judge a layout's structure before anything
is fabricated.

### Vocabulary

- You write **rules**.
- The projection step **enforces** them against an extraction.
- What enforcement finds are **violations**.
- A rule's **enforcement level** says what a violation does: a **required** rule
  fails the step, and an **advisory** rule reports without failing it.

Other words are taken or misleading. "Assertion" suggests stopping execution.
`projections check` already tests a projection end to end, and validation is
schema validation. "Verification" names the discipline, not what a rule does.
"Lint" and "review" describe neighboring activities, not this one.

## What it is, and isn't

- **Not test automation.** Tests exercise _behavior_ by running code paths and
  observing outputs. Enforcing rules evaluates them over an extracted model
  without executing any repository code.
- **Not static analysis of source.** Rules inspect the extracted model rather
  than raw syntax, so the same rule works whether the model came from a parser,
  a compiler API or an assembled container.
- **Not formal verification.** There are no formal semantics or mathematical
  proofs; a verdict is only as strong as the underlying model (see
  [Soundness](#soundness-completeness-and-scope)).
- **Not a judgment of a change.** Rules judge one extraction (see
  [Rules judge one extraction](#rules-judge-one-extraction)).

Extraction itself can still run code. DI extractors build the real container,
`efcore-schema` runs application startup, `spring-di` builds the application
context, and `terraform-infrastructure` runs `terraform plan`. That execution is
just _assembly_: bootstrapping the system far enough to inspect its structure,
then stopping. Enforcement inherits whatever that assembly observed, including
its dependence on execution inputs.

### Prior art

Architecture conformance tools and "architectural fitness functions" are well
established: dependency-cruiser, Nx module boundaries, eslint-plugin-boundaries,
ArchUnit, import-linter, deptrac and jQAssistant. The closest relative is
**policy as code over structured models**, such as OPA/Conftest judging
Terraform plans. Each of those tools, however, is tied to one ecosystem or one
model format. In hardware, design rule checks play the same role for chip
layouts.

## Rules judge one extraction

| Part       | Judges                     | Example                                 |
| ---------- | -------------------------- | --------------------------------------- |
| Extractor  | Nothing: produces facts    | `npm-package` entities and dependencies |
| Rules      | One extraction             | "This is never allowed."                |
| Comparator | Nothing: explains a change | "This change introduces that."          |
| Renderer   | Nothing: shows either      | A graph, a schema, a table              |

The extractor gathers facts about one revision, rules say whether those facts
obey the team's constraints, the comparator explains what changed between two
revisions, and the renderer draws either.

A rule never judges a comparison or a change. A rule about a change passes or
fails depending on which two revisions happen to be compared. Suppose a package
may have at most one dependency. Two pull requests each add one. A rule about
each pull request's own change passes both, and the default branch then has two.
A rule about the extraction catches it on the default branch, and before merge
on the second pull request's merge commit if that pull request's checks run
after the first one merges (a required up-to-date branch or a merge queue).

"Ratchet" rules, which flag only the violations a change introduces, judge a
state constraint too, but their verdict still depends on a baseline. Compared
against the updated base, the second pull request above introduces a violation;
compared against the base it branched from, it doesn't. And once a violation
reaches the default branch, it is pre-existing in every later comparison, so no
ratchet reports it again. This proposal keeps the verdict on one extraction and
handles existing violations with recorded exceptions instead (see
[Existing violations](#existing-violations)).

Comparators keep explaining and classifying changes for reviewers: breaking,
additive, compatible. That is presentation, never a pass or fail. A breaking
change is sometimes intentional, so counting breaking changes is not a gate
either.

### Enforced in the projection step

Rules are enforced in the projection step: build, test, lint, project. The
companion proposal,
[project, a development verb](https://github.com/githubnext/projections/pull/365),
describes that step. It projects the commit the job checked out and only that
commit; on a pull request that is GitHub's merge commit, which is what lets a
rule about the extraction catch the example above before merge. A violation of a
required rule is reported as a failed check, separately from an extraction
failure, the way a failing test is reported separately from a build break.

## Why Projections is a good home for it

1. **One model across ecosystems.** A rule written over `graph/v0` `depends-on`
   relationships works across npm workspaces, Cargo, NuGet and any custom
   extractor emitting that schema. The schema families give you a portable
   vocabulary.
2. **Violations have stable identities.** Projections already computes identity
   and correspondence between revisions. Because violations point at entities
   and relationships, a comparison view can show a reviewer which violations are
   new and which were already there, without that difference deciding anything.
3. **Violations drawn right on the projection.** Instead of printing a wall of
   text, a violation can highlight the offending entities and relationships
   inside the renderer, using the same visual channels as change emphasis.
4. **Safe, deterministic evaluation.** The Engine, a pure, sandboxed core,
   evaluates rules over documents that may come from CI artifacts. Evaluation
   requires no trust and produces the same verdict for the same inputs.

## Soundness: completeness and scope

Structural verification is only trustworthy if it is honest about what the model
can and cannot show.

### Positive and negative rules

- **Positive** rules ("A depends on B", "table `orders` exists") are as reliable
  as the extractor's _precision_.
- **Negative and universal** rules ("no path from A to B", "every service has an
  owner") also require the extraction to be _complete_ for the relevant
  relationship kinds, because they make a closed-world assumption. Dynamic
  imports, reflection, code generation and runtime wiring can easily hide edges
  from a static parser.

A pass has to mean "absent from a model known to be complete for this
relationship kind", not merely "we didn't spot it." Otherwise the rule offers
false confidence, which is worse than no rule at all.

**Requirement:** extractors must declare completeness per entity and
relationship kind (such as `complete`, `partial` with stated limitations, or
`unknown`), alongside existing per-item `confidence` (`authoritative`,
`derived`, `inferred`) and provenance `limitations`. Any negative or universal
rule over data not declared complete returns **inconclusive**, never pass.

Execution-based extraction helps here. A constructed container is the ground
truth of what is registered, including reflective, conditional and
convention-based registrations that a static scanner would miss, so a DI
extractor can often declare its registrations complete where a parser cannot.

### Scope: inputs

When extraction runs code, the model depends on its inputs: profiles,
environment variables, config files, feature flags and selected targets. A
verdict therefore holds **for a specific set of extraction inputs**. "Holds
under the `production` profile" and "holds under `development`" are separate
claims. Determinism still holds (the same pinned inputs yield the same verdict),
and every verdict records the inputs and provenance it was evaluated against.

### Outcomes

Enforcing a rule has one of four outcomes:

| Outcome        | Meaning                                                                                                          |
| -------------- | ---------------------------------------------------------------------------------------------------------------- |
| `pass`         | The model supports the rule, and it is complete enough for a negative or universal rule.                         |
| `violation`    | The model contains a counterexample, which is reported with the IDs of the offending entities and relationships. |
| `inconclusive` | The rule needs completeness or data the extraction doesn't declare. The result says what's missing.              |
| `error`        | The rule is invalid for this schema, for example an unknown kind or a type mismatch.                             |

A violation always comes with a concrete counterexample because it was actually
observed. A pass on a negative rule is only as strong as the extractor's
declared completeness.

## Shape of the feature

### Where rules live

Rules are declarative and live beside the projection definition, in a sibling
`<id>.rules.yaml` next to `.github/projections/<id>.json`, the way a comparator
lives in `<id>.comparator.yaml`. They are versioned with the repository. The
projection step reads them from the commit it projects, the way a linter reads
its configuration from the checkout, so a pull request that loosens a rule
changes a file reviewers can see. Whether rules also need the protection
comparators have in hosted views, which judge a pull request with the base
revision's comparator, is an open question.

### What rules can say

Version one covers the most common rules without a general query language:

- **Forbidden or required relationships** between selectors (kind, ID pattern
  and `data` predicates), optionally **transitive** (reachability across chosen
  relationship kinds).
- **Cardinality**, such as at most one entity of a given kind matching a
  predicate.
- **Attribute constraints** on entities or relationships (for example,
  `data.lifetime != "transient"` for kind `registration` in scope X).

Selectors match IDs and kinds by exact string or glob, never fuzzy labels,
consistent with the rest of the protocol.

### Rule format

Rules could reuse the sandboxed CEL engine comparators already run
(`rules.wasm`), keeping evaluation deterministic and cost-metered. Each rule
specifies:

- an `id`
- a `description`
- `over`: `entities`, `relationships` or the whole `document`
- `where`: which items the rule applies to
- `must`: the condition each matched item must meet
- `enforcement`: `required` or `advisory`
- a `message` evaluated for each violating item

Here is how "renderers stay pure" would look:

```yaml
format: projections.rules
version: 0
rules:
  - id: renderers-stay-pure
    description: Renderers do no filesystem, process or network I/O.
    over: entities
    where: >-
      item.kind == 'npm-package' &&
      item.data.?path.orValue('').startsWith('packages/renderers/')
    must: >-
      !item.data.?capabilities.orValue([]).exists(c, c in ['fs', 'network',
      'process'])
    enforcement: required
    message: >-
      'renderer ' + prose.code(item.id) + ' uses ' +
      item.data.capabilities.filter(c, c in ['fs', 'network',
      'process']).join(', ')
```

### Facts come from the extractor

Anything that requires a parser or compiler stays in the extractor; rules only
inspect the extracted document. Facts are keyed by modules or logical units,
never by file lines. Files and line numbers belong in evidence, which
comparisons ignore, so moving code around doesn't spuriously create or clear a
violation.

### Graph rules

Judging one item at a time isn't enough for every rule. Whole-document rules
need graph helpers like reachability and cycle detection ("no path from A to B",
"no cycles among crates"), and their violations won't always point to a single
item.

### Evaluation

The Engine evaluates rules within bounds on time, memory and result size, and
stays pure and deterministic. Per-item rules fit CEL directly. Transitive
reachability, cycles and joins between entities and relationships fit a
Datalog-style model (similar to CodeQL), which could sit behind the graph
helpers.

If the built-in helpers later turn out to be too narrow, we can pick an escape
hatch from:

- **Rego** (OPA): familiar to platform and security teams for policy over
  structured documents.
- **GQL / Cypher**: graph-native and ISO-standardized (GQL), giving the richest
  path queries.
- A **Wasm rule module** running under the same sandbox contract as comparators,
  for teams that need arbitrary logic.

We recommend shipping the built-in helpers first and letting real usage tell us
which escape hatch is needed.

### Existing violations

When a team adopts a new rule, it usually starts with existing violations.
Rather than leaving the rule `advisory` until everyone learns to ignore it, we
could follow considered's model (`.considered.yaml`): strict rules paired with
recorded exceptions. Each exception names the item, explains why it exists and
caps it at its current value, so debt can shrink but never grow. The exceptions
are part of the revision, so the rule still judges one extraction.

`advisory` stays useful for rules being tried out, and for rules whose
extraction is only partly complete.

## Worked examples

These concrete rules stress-test the design. Most come from this repository's
self-topology projection (`.github/projections/self-topology*`), whose
comparator today keeps a `violations` list over the After revision in its
metadata because there is nowhere to enforce rules on one extraction.

- **Renderers never depend on the CLI.** Over relationships: no non-`contains`
  relationship from a `renderers` area entity to a `cli` entity (per item).
- **Renderers do no I/O.** Over entities, as shown above (per item).
- **No `serde_json` outside the engine's boundary modules.** Over the engine
  crate's modules. Today this has real debt (5 modules), making it a good test
  for recorded exceptions.
- **No dependency cycles between crates.** Over the whole document using a cycle
  helper; the violation is the cycle itself rather than one item.
- **Every public HTTP route has auth.** From the t3code exploration: over route
  entities, requiring an auth relationship or attribute. This illustrates the
  split in responsibility: the extractor emits whether a route is authenticated,
  and the rule judges it.
- **Skins depend only on the primitive contract.** Over relationships: no
  production dependency from a host UI skin to a first-party package other than
  the primitive contract (per item). This is the rule below.

### The first rule we enforce on Projections

The [host UI architecture proposal](host-ui-architecture.md) writes the host's
views once, against a contract of primitive controls, and leaves each skin only
an implementation of those primitives and a map of theme tokens. Its structural
safeguard is that a skin may depend on no first-party package but the contract,
so it cannot grow a feature of its own. That is the first rule we intend to
enforce on Projections itself: we use the feature on our own repository before
we ask anyone else to.

It is deliberately a rule over a single extraction, as
[Rules judge one extraction](#rules-judge-one-extraction) requires. It judges
one `workspace-dependencies` extraction of this repository and holds or fails
for that revision alone, whichever revision it is compared with. The extractor
supplies the facts (each workspace package as `workspace:<name>`, each declared
dependency as a relationship of its dependency kind with `from` and `to`), and
the rule only judges them. It lives in
`.github/projections/workspace-dependencies.rules.yaml`, beside a
`workspace-dependencies` projection definition:

```yaml
format: projections.rules
version: 0
rules:
  - id: skins-depend-only-on-primitives
    description: >-
      A host UI skin implements the primitive contract and theme tokens, and
      depends on no other first-party package.
    over: relationships
    where: >-
      item.kind in ['dependencies', 'peerDependencies', 'optionalDependencies']
      && item.from.startsWith('workspace:@githubnext/projections-skin-') &&
      item.to.startsWith('workspace:')
    must: >-
      item.to == 'workspace:@githubnext/projections-host-primitives'
    enforcement: required
    message: >-
      'skin ' + prose.code(item.from) + ' depends on ' + prose.code(item.to) +
      '; a skin may depend only on the primitive contract'
```

A skin's dependencies on its own component library are external packages, so the
rule leaves them alone. Development dependencies are outside it too, so a skin's
tests can use test tooling. Until enforcement ships, the layer table in
`tools/scripts/check-boundaries/layers.mjs`, which `npm run check:boundaries`
enforces, holds the same line; once the rule is enforced, the two should agree,
and a disagreement between them is a defect in one of them.

## Surfaces

### In the projection step

- The step enforces every rule for each projection it extracts, records the
  outcomes beside the extraction documents in the run's artifact, and reports a
  violation of a required rule as a failed check, separate from extraction
  failures.
- `inconclusive` outcomes and advisory violations are reported without failing
  the step, unless a strict setting says otherwise.
- Locally, running the same step reports the same outcomes, with human-readable
  output by default and `--json` for tooling.

### In the picture

Violations reach the renderer as item annotations. The protocol already supports
annotations with tones, and the shared kit renders them consistently alongside
change badges, so renderers don't have to invent anything new.

Violations describe the state of a revision, not a diff, so they remain visible
after a comparison animation finishes and don't compete with change emphasis.

### Around the picture

Hosts surface violations in three places:

- a count in the summary bar ("2 rule violations") that filters the view to
  violating items
- the rules broken by the selected item, with their messages, inside the detail
  card
- a dedicated list for whole-document violations that don't belong to a single
  item, like a dependency cycle or a missing requirement

An inconclusive rule explains what completeness or data is missing.

### Outside the view

- In VS Code, a rules section in the sidebar and possibly the Problems panel,
  linking back to the item.
- The agent view tools (`current_view`) include the violations on screen, and
  the authoring skill teaches agents to write rules alongside custom
  projections.

### Comparisons

A comparison view can show violations from both revisions. Only violations
absent from the earlier revision are emphasized, while ones already there stay
muted. This replaces the hand-rolled violation bookkeeping in today's
self-topology comparator. It is presentation: whether the step passes depends
only on the revision it projected.

## Plan

1. **Completeness metadata.** Add per-kind completeness to the extraction
   contract and schemas, and update built-in extractors to declare it honestly
   (DI containers: complete for registrations; lockfile dependency graphs:
   complete for resolved packages; convention-based samples: partial). This pays
   off immediately because renderers and the Inspector can display coverage.
2. **Rule format and evaluator.** Define the rule schema (selectors,
   relationship and path constraints, cardinality, attributes, enforcement
   levels, recorded exceptions), build evaluation into the Engine with the four
   outcomes and concrete counterexamples, and add conformance vectors matching
   the existing Engine test vectors.
3. **Projection step.** Enforce rules in the projection step, record outcomes in
   the run's artifact, and report violations from the Action as a failed check.
4. **Presentation.** Add violations to the renderer annotations, the summary
   bar, the detail card and a whole-document list in the Inspector and hosted
   view.
5. **Escape hatch.** Choose Rego, GQL or Wasm rule modules based on real rules
   users couldn't express with the built-in helpers.

## Open questions

- **A new part to learn.** New users already have three concepts (extractor,
  comparator, renderer). Should rules be a fourth top-level part next to them,
  or live inside an existing one? The extra conceptual weight is why the
  assertions proposal was shelved, and it is the main trade-off here.
- **Ownership.** Should a rules file belong to one projection, or bind to a
  domain model (like `architecture/v0`) so any projection sharing that shape can
  reuse it?
- **Strictness.** Should `inconclusive` fail the step by default? Probably not
  locally, and configurable in CI, so partial extractors don't turn every
  pipeline red.
- **Rule location and trust.** Rules are read from the commit being projected.
  Should hosted views, like they do for comparators, show a pull request's
  violations under the base revision's rules?
- **Exceptions.** What format should record existing violations, and where
  should it live?
- **Cross-projection rules.** Some valuable rules span projections ("every
  service in the architecture projection has a database in the schema
  projection"). Is that in scope, and how would identity join across schemas?
- **Inputs as part of the claim.** Should a rule be able to require specific
  extraction inputs (profiles, targets), so "holds under `production`" is
  enforced rather than incidental?
- **Performance.** Graph rules on large extractions need bounds, much like the
  cost metering that bounds comparator rules today.
- **Authoring and testing.** How should agents write and test rules? A
  `*.rules.test.yaml` format that `projections check` runs, mirroring comparator
  tests, is the natural starting point.
- **Where violations show.** Their own check run, the step summary, or
  annotations on the files the rules point at (an open question in the companion
  proposal too).
