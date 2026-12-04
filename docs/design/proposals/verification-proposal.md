# Proposal: structural verification

Status: **proposal**. Nothing here is implemented yet. This document lays out
the premise, boundaries and phased plan for writing rules over extractions and
having the projection step enforce them. It absorbs the shelved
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
- An **exception** records a known violation, with a reason, so that it is
  reported without failing the step.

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
[Exceptions](#exceptions)).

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
[Enforcement in CI](#enforcement-in-ci) gives the step's flow.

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
lives in `<id>.comparator.yaml`. Each rule's exceptions live under the rule in
the same file, and the rules' tests in a sibling `<id>.rules.test.yaml` (see
[Rule tests](#rule-tests)). They are versioned with the repository. The
projection step reads them from the commit it projects, the way a linter reads
its configuration from the checkout, so a pull request that loosens a rule or
adds an exception changes a file reviewers can see. Whether rules also need the
protection comparators have in hosted views, which judge a pull request with the
base revision's comparator, is an open question.

### Who writes rules, and who reads them

Coding agents will write nearly every rule, as they already write nearly every
comparator; people will rarely type CEL. The format is therefore designed for
two readers, and saving keystrokes is not a goal:

1. **A person reviewing a diff.** A change to a rules file should say, in the
   diff alone, which constraint moved and which violation was accepted. Rules
   name the sets they constrain, keep shared data in tables a reviewer can scan,
   and state common constraints in a fixed vocabulary (`never`, `only`,
   `require`) whose meaning does not depend on reading an expression.
2. **An agent that must get the rule right.** The format gives an agent
   immediate, specific feedback:
   - a strict schema: every key is known, every reference to a selector, table
     or column must resolve, and anything else is an error, not a silent no-op;
   - type-checked expressions: each CEL expression is checked when the file
     loads against the fields the extraction's schema family declares, so a
     misspelled declared field or a comparison of a list with a string fails
     before any extraction runs. Extractor-specific `data` fields (such as
     self-topology's `capabilities` or Cargo's `kinds`) are not declared by any
     schema family today, so they are typed only where the extractor publishes a
     schema for its `data`; until then they are dynamic, and only rule tests
     catch a mistake in them. Publishing those schemas is a prerequisite for the
     full guarantee;
   - [rule tests](#rule-tests), in the same shape as comparator tests, so an
     agent can show that a rule fires on a counterexample and stays silent on a
     conforming extraction;
   - self-explaining violations: every violation names its rule, the offending
     items by ID and the reason in words, so the agent (or person) reading a
     failed step knows what to change without opening the rules file.

The constructs below exist only where they make a rule easier to review.
Anything they cannot express is written in CEL (`where`, `must` and `message`),
the expression language comparators already use.

### Rule format

```yaml
format: projections.rules
version: 0
selectors: # optional: named sets of entities and relationships
  entities: {}
  relationships: {}
tables: {} # optional: named data tables
constants: {} # optional: named values for CEL
rules: [] # the rules, each with its exceptions
```

#### Selectors

A selector names a set of entities or relationships once, with a description, so
each rule that uses it reads as a sentence and a reviewer checks the set in one
place. A rule refers to a declared selector by name, or writes one inline.

An **entity selector** matches an entity when every field it gives matches:

| Field   | Matches                                                                               |
| ------- | ------------------------------------------------------------------------------------- |
| `kind`  | The entity's kind, exactly; a list matches any of its kinds.                          |
| `id`    | The entity's ID, by glob; a list matches any of its globs.                            |
| `path`  | The entity's `data.path`, by glob; a list matches any of its globs.                   |
| `data`  | Each named `data` field: a string by glob, any other value exactly, a list by any-of. |
| `not`   | An entity the given selector (a name or an inline selector) does **not** match.       |
| `where` | A CEL predicate over `item`, for anything the fields above cannot say.                |
| `table` | Only inside `only`: an entity the source's row of the named table lists (see `only`). |

A **relationship selector** takes `kind`, `data`, `not` and `where` in the same
way. Globs have two wildcards only: `*` matches any characters except `/`, and
`**` matches any characters including `/`. There are no character classes or
alternations, so a glob means exactly what it shows. Selectors never match
labels.

```yaml
selectors:
  entities:
    renderers:
      description: Renderer packages, without the test infrastructure beside them.
      kind: npm-package
      path: 'packages/renderers/**'
      not: {path: [packages/renderers/harness, packages/renderers/testing]}
  relationships:
    production:
      description: Dependencies a workspace needs at run time.
      kind: [dependencies, peerDependencies, optionalDependencies]
```

#### Tables and constants

A **table** is plain YAML data a reviewer can scan row by row, such as a
repository's layer table. It declares a `key` (`id`, `path` or `data.<field>`),
the `columns` its rows may have, and its `rows`. An entity's row is the first
row whose key glob matches the entity's key; a column absent from a row is
empty. Every value listed in a column is a glob over the same key, so a table
names entities the same way throughout. In CEL, `tables.<name>.row(entity)`
returns the entity's row as an optional value.

A **constant** is a named YAML value for CEL, available as `constants.<name>`,
for data more than one CEL rule shares. Shorthands take literal lists, so a
reviewer sees the values in the rule itself.

The YAML subset rules files are read with, like comparators, allows no anchors
or aliases, so tables and constants are the only way to share data.

#### Rules

Every rule has an `id`, a `description`, an `enforcement` level, exactly one
body, an optional `message` and optional `exceptions`. The bodies are:

| Body        | Judges                    | Says                                                                         |
| ----------- | ------------------------- | ---------------------------------------------------------------------------- |
| `never`     | relationships, or paths   | No relationship (or path) leads from one set to another.                     |
| `only`      | relationships             | Relationships from one set lead only to the targets the rule allows.         |
| `require`   | entities' `data` fields   | Selected entities' list fields contain none of, or only, the listed values.  |
| `must`      | entities or relationships | A CEL condition holds for each selected item.                                |
| `cycles`    | the whole document        | No cycle exists among the selected entities over the selected relationships. |
| `one-value` | the whole document        | The selected entities agree on one value of a `data` field.                  |

**`never`** forbids relationships from `from` to `to`, optionally only `via`
relationships of a given selector. With `transitive: true`, it forbids any path
whose every step matches `via`; the violation's evidence is the shortest such
path.

```yaml
- id: ui-never-reaches-db
  description: The UI never depends on the database layer, directly or not.
  enforcement: required
  never:
    from: {id: 'workspace:@acme/ui'}
    to: {id: 'workspace:@acme/db'}
    via: {kind: dependencies}
    transitive: true
```

**`only`** judges each relationship from `from` to `to` (both optional, meaning
any entity) that matches `via`, and requires it to match one entry of `allow`.
Each entry gives a target selector `to` and, optionally, its own `via`. In an
entry, `to: {table: <name>, column: <column or columns>}` resolves the
_source's_ row of that table and allows the targets its column lists. A source
with no row in the table is outside the rule; a separate rule requires rows
where that matters, so a missing row is reported as a missing row, not as every
one of the source's dependencies.

**`require`** constrains list-valued `data` fields of the entities `select`
matches, by field path relative to `data`. `none-of` makes each listed value the
field contains a violation, and `subset-of` makes each value the field contains
that is not listed a violation. An absent field is an empty list, and, because
both are negative constraints, the rule is inconclusive unless the extraction
declares the field complete.

**`must`** is CEL. It names what it judges (`over: entities` or
`over: relationships`), may narrow it with `select` and `where`, and gives the
condition each item must meet. Over entities, `select` is an entity selector;
over relationships, it takes `from`, `to` and `via`, as `never` does. In
relationship rules, `from` and `to` are the endpoint entities; anywhere,
`entity(id)` looks one up. A `must` rule requires a `message`, since there is no
fixed vocabulary to generate one from.

**`cycles`** reports each strongly connected component of more than one entity,
or an entity related to itself, among the entities `among` selects (default:
all) over the relationships `via` selects. Reporting components rather than
elementary cycles keeps the result linear in the size of the graph and stable
when one more edge closes another loop inside the same component.

**`one-value`** reports when the entities `of` selects hold more than one
distinct value of the `data` field `field` names, for example
`one-value: {of: released-workspaces, field: version}` for packages released in
lockstep.

#### Violations and their messages

A violation is keyed by its rule and by IDs from the extraction:

| Body                   | `item`                             | `detail`            |
| ---------------------- | ---------------------------------- | ------------------- |
| `never`, `only`        | the relationship's source entity   | the target entity   |
| `require`              | the entity                         | the offending value |
| `must` (entities)      | the entity                         | none                |
| `must` (relationships) | the relationship's source entity   | the target entity   |
| `cycles`               | the component's member IDs, sorted | none                |
| `one-value`            | the distinct values found, sorted  | none                |

Relationships are keyed by their endpoints rather than by their own IDs because
endpoint IDs are what a reader recognizes, and because relationship IDs encode
extractor details (one extractor writes `bundles:a->b`, another a JSON tuple).
Several relationships between the same pair, such as a dependency and a bundle,
are one violation with each relationship as evidence. The `detail` lets a rule
report several violations on one item, each of which can be excepted on its own.

Shorthand bodies generate their message from the rule's vocabulary, the
selectors' names and the items, for example:

> `npm:@githubnext/projections-renderer-gallery` bundles
> `npm:@githubnext/projections-cli`: `presentation` never reaches `collection`
> (presentation-never-reaches-collection).

A rule may override the generated message with its own CEL `message`.

### Facts come from the extractor

Anything that requires a parser or compiler stays in the extractor; rules only
inspect the extracted document. Facts are keyed by modules or logical units,
never by file lines. Files and line numbers belong in evidence, which
comparisons ignore, so moving code around doesn't spuriously create or clear a
violation.

### Evaluation

The Engine evaluates rules within bounds on time, memory and result size, and
stays pure and deterministic. Per-item rules fit CEL directly. Transitive
reachability, cycles and joins between entities and relationships fit a
Datalog-style model (similar to CodeQL), which could sit behind the shorthands
and document rules.

If the built-in bodies later turn out to be too narrow, we can pick an escape
hatch from:

- **Rego** (OPA): familiar to platform and security teams for policy over
  structured documents.
- **GQL / Cypher**: graph-native and ISO-standardized (GQL), giving the richest
  path queries.
- A **Wasm rule module** running under the same sandbox contract as comparators,
  for teams that need arbitrary logic.

We recommend shipping the built-in bodies first and letting real usage tell us
which escape hatch is needed.

## Exceptions

When a team adopts a new rule, it usually starts with existing violations.
Rather than leaving the rule `advisory` until everyone learns to ignore it, it
can be `required` with its existing violations recorded as exceptions. Each
exception names the violation by ID, says why it is acceptable, and, for a
counted violation, caps the count, so debt can shrink but never grow. `advisory`
stays useful for rules being tried out, and for rules whose extraction is only
partly complete.

### Format

Exceptions are listed under the rule they belong to, so a reviewer sees a rule
and what it tolerates together, and deleting a rule deletes its exceptions:

```yaml
rules:
  - id: engine-json-at-the-boundary
    # …
    exceptions:
      - item: crate:projections-engine
        detail: src/pairing
        reason: >-
          Pairing selects, from a definition read as untyped JSON, the part the
          definition digest covers.
```

Each entry has:

- `item`: the violation's item, an ID from the extraction (or, for a document
  rule, the sorted list the table above gives). It is never a file or a line.
- `detail`: the violation's detail, when the rule reports one. An entry with a
  `detail` excepts exactly that violation.
- `via`: for a relationship rule, a relationship selector the excepted
  violation's relationships must all match. Because a violation is keyed by its
  endpoints, it collects every relationship between them; `via` keeps an
  exception granted for one kind of use (a build-time bundle) from also covering
  another (a run-time load) between the same pair.
- `max`: instead of `detail`, a cap on how many of the rule's violations on
  `item` are excepted, whatever their details. It suits debt that is counted
  rather than named, such as a package's twenty dependencies on a library it is
  migrating away from.
- `reason`: why the violation is acceptable, in a sentence a reviewer can judge.
  It is required and may not be empty.

An entry with neither `detail` nor `max` excepts the item's single violation
without a detail, such as a `must` rule's or a cycle's.

### Matching

After evaluation, each violation is matched against its rule's exceptions:

- A violation an entry matches (its rule, `item` and `detail`, and, if the entry
  gives `via`, every one of its relationships) is **excepted**: it is reported,
  with the entry's reason, and does not fail the step.
- A violation no entry matches is **unexcepted**: it fails the step for a
  `required` rule and is reported as a warning for an `advisory` rule.
- An entry is **stale** when it matches no violation, or when its `max` exceeds
  the number of violations it covers. A stale entry fails the step at either
  enforcement level, because it is a defect in the rules file rather than in the
  system: the debt it recorded was paid, and the file must say so.
- An entry can be stale only when the rule's outcome is conclusive. If the
  extraction does not declare complete the data the rule reads, a missing
  violation may be a gap in the model rather than paid debt, so the rule is
  `inconclusive`, its entries are kept as they are, and none is reported stale.
- When an item has more violations than its entry's `max`, none of them is
  excepted. Deciding which one is new would need a second revision to compare
  with, which is exactly what a rule must not depend on.

### Recording and paying down

Agents record and pay down exceptions through the CLI rather than by editing
YAML: a command such as `projections enforce --record` rewrites the rules file
from the current verdict. For rules with a conclusive outcome, it removes stale
entries and lowers each `max` to the current count; it leaves the entries of an
inconclusive rule untouched; with `--add`, it also appends an entry for each
unexcepted violation, with an empty `reason` that the schema rejects until
someone writes one. Paying down debt is therefore a diff that only deletes or
lowers, and accepting new debt is a diff that adds a reasoned entry, both of
which a reviewer can judge at a glance. The command preserves the file's
comments and order; `considered variance add`, which strips comments from
`.considered.yaml`, shows why that matters for a file people review.

### Compared with this repository's allowlists

This repository already runs strict checks with recorded exceptions:

| File                                         | Keyed by   | Records                                   | Stale entries                            | Rewritten by                      |
| -------------------------------------------- | ---------- | ----------------------------------------- | ---------------------------------------- | --------------------------------- |
| `.portability.yaml`                          | path, rule | a reason                                  | fail when they no longer match           | hand                              |
| `.silent-failures.yaml`                      | path       | an exact count and a reason               | fail when the count is higher or lower   | hand                              |
| `.considered.yaml` (`variances`)             | path       | a ceiling per metric, a kind and a reason | printed in every report; removed by hand | `considered variance add`         |
| `tools/scripts/check-machines/baseline.json` | path       | a count                                   | the count only shrinks                   | `--update`, which never raises it |

Rule exceptions keep what those share: an entry per accepted violation, a
reason, a count where the debt is counted, and failure when an entry outlives
the debt it recorded. Like Considered's variances, they live in the file that
holds the rules and are rewritten by a command. They differ in one respect:
those checks judge source text, so they key by path, and rule exceptions key by
extraction ID, because rules judge the extracted model.

## Enforcement in CI

### The flow

The CI `project` step runs, for each projection:

1. **Extract.** The extractor produces the extraction. Extractors never see
   rules or exceptions, so a rule cannot change the facts it judges.
2. **Load.** The step loads the rules file, with its exceptions, from the same
   checked-out commit, and validates it against the schema and the extraction's
   schema family.
3. **Evaluate.** The Engine evaluates every rule against the extraction and
   produces violations keyed by rule, item and detail, with their messages and
   evidence.
4. **Match.** The step matches violations against exceptions, as
   [Matching](#matching) describes: excepted violations are reported but don't
   fail; unexcepted ones fail for `required` rules and warn for `advisory` ones;
   stale exceptions fail.
5. **Emit.** The step writes a verification document beside the extraction in
   the run's artifact. The CI log, the viewer and opt-in pull request comments
   all show that document.

The verification document has its own schema, format `projections.verification`,
version 0:

```json
{
  "format": "projections.verification",
  "version": 0,
  "projection": "self-topology",
  "revision": "4f1c…",
  "extraction": {"digest": "sha256:…", "inputs": {}},
  "rules": {"path": ".github/projections/self-topology.rules.yaml", "digest": "sha256:…"},
  "outcome": "pass",
  "results": [
    {
      "rule": "engine-json-at-the-boundary",
      "enforcement": "required",
      "outcome": "violation",
      "violations": [
        {
          "item": "crate:projections-engine",
          "detail": "src/pairing",
          "message": "`crate:projections-engine` uses `jsonValue` in `src/pairing`, outside `src/main`, `src/parse`, `src/wasm` (engine-json-at-the-boundary).",
          "evidence": {"entities": ["crate:projections-engine"], "relationships": []},
          "excepted": {"reason": "Pairing selects, from a definition read as untyped JSON, …"}
        }
      ],
      "staleExceptions": []
    }
  ]
}
```

The document's `outcome` is `fail` when a required rule has an unexcepted
violation, when an exception is stale or when a rule is in `error`, and `pass`
otherwise; whether `inconclusive` fails is the strictness question below.

### Why this still judges one revision

Every input to the verdict comes from one commit: the extraction of that commit,
and the rules and exceptions read from that commit. Nothing is compared with a
base revision or a stored baseline. Exceptions do not turn the rule into a
ratchet: they are part of the revision, reviewed like code, and they say which
violations that revision accepts. Two pull requests that each add a violation
must each add an exception, and the merge of both contains both, visibly.

### Why the keys are IDs

An extraction ID names the same unit at every revision, whatever else changes
around it; a file line moves whenever code is added above it. Keying exceptions
by ID means an exception survives reformatting and moves, and ends only when the
violation itself does. It also makes exceptions the same identities the rest of
Projections uses, so the viewer can draw an excepted violation on the item it
names, and a comparison can match violations between revisions without any
line-mapping heuristics.

## Rule tests

Rules are tested the way comparators are. A sibling `<id>.rules.test.yaml`,
format `projections.rules-tests` version 0, holds cases, and
`projections check -p <id>` runs them. Each case gives one extraction (rules
judge one, so there is no before and after) and the violations the rules must
report: each by `rule`, `item` and, where the rule reports one, `detail`. Every
case lists every violation, so a rule that fires too often fails as surely as
one that never fires.

```yaml
format: projections.rules-tests
version: 0
cases:
  - name: a renderer that uses the network is impure, and test infrastructure is exempt
    extraction:
      protocolVersion: 0
      schema: architecture/v0
      entities:
        - id: npm:graph
          kind: npm-package
          label: renderers/graph
          data: {path: packages/renderers/graph, capabilities: [dom, network]}
        - id: npm:testing
          kind: npm-package
          label: renderers/testing
          data: {path: packages/renderers/testing, capabilities: [fs]}
      relationships: []
    expect:
      violations:
        - {rule: renderers-stay-pure, item: npm:graph, detail: network}
```

Cases evaluate rules without their exceptions: a rule's tests say what the rule
means, and its exceptions say what one revision of one repository accepts. Two
checks keep agents honest: every rule must have at least one case in which it
reports a violation, so a rule that can never fire is caught, and every case
must state the extraction's schema, so its expressions are type-checked against
the same schema family as the real extraction. For extractor-specific `data`
fields that no schema declares, the cases are the only check.

## Worked examples

These ten rules for this repository stress-test the format. They come from a
survey of the invariants this repository documents and of the checks that
enforce them today; the counts are those on `main` when it was written. Each
file sits beside its projection's definition. `workspace-dependencies` and
`cargo-dependencies` need definitions that name those built-in extractors;
`self-topology` exists.

### `workspace-dependencies.rules.yaml`

The npm layer table moves from `tools/scripts/check-boundaries/layers.mjs` into
a table reviewers can see beside the rules that use it. The table below shows
its first rows; the rest follow today's table entry for entry, in order.

```yaml
format: projections.rules
version: 0

selectors:
  entities:
    workspaces:
      description: Every workspace but the repository root.
      kind: package
      not: {path: '.'}
    skins:
      description: Host UI skins.
      kind: package
      id: 'workspace:@githubnext/projections-skin-*'
    primitives:
      description: The host UI primitive contract every skin implements.
      id: workspace:@githubnext/projections-host-primitives
    non-skins:
      description: Every workspace that is not a skin.
      kind: package
      not: skins
    component-libraries:
      description: Component and icon libraries for host UI.
      kind: external-package
      id:
        - 'package:@radix-ui/*'
        - 'package:@vscode-elements/*'
        # A package installed at several versions also appears as
        # `package:<name>@<line>`; the scoped globs already match those.
        - package:@vscode/codicons
        - 'package:@vscode/codicons@*'
        - package:lucide-react
        - 'package:lucide-react@*'
        - package:cmdk
        - 'package:cmdk@*'
        - package:class-variance-authority
        - 'package:class-variance-authority@*'
  relationships:
    production:
      description: Dependencies a workspace needs at run time.
      kind: [dependencies, peerDependencies, optionalDependencies]
    development:
      description: Dependencies for tests, builds and bundling only.
      kind: devDependencies

tables:
  layers:
    description: >-
      The npm workspaces' layering, bottom to top. A workspace's row is the
      first whose path matches its directory. `production` lists the workspaces
      it may depend on; `development` lists those it may also use in
      development only.
    key: path
    columns: [production, development]
    rows:
      - {path: packages/schemas}
      - {path: packages/machine}
      - {path: packages/engine/js, production: [packages/schemas]}
      - {path: packages/comparators/runtime/js, development: [packages/engine/js]}
      - {path: packages/renderers/sdk, production: [packages/schemas]}
      - path: packages/renderers/kit
        production: [packages/schemas, packages/renderers/sdk]
        development: [packages/engine/js]
      # … the remaining rows of today's table, in its order …
      - {path: tools/cli}

rules:
  - id: workspaces-depend-downward
    description: >-
      Workspaces depend strictly downward: each depends only on the workspaces
      its layer lists.
    enforcement: required
    only:
      from: workspaces
      to: workspaces
      allow:
        - via: production
          to: {table: layers, column: production}
        - via: development
          to: {table: layers, column: [production, development]}

  - id: every-workspace-has-a-layer
    description: Every workspace has a row in the layer table.
    enforcement: required
    over: entities
    select: workspaces
    must: tables.layers.row(item).hasValue()
    message: >-
      prose.code(item.id) + ' at ' + prose.code(item.data.path) + ' has no row
      in the layer table; add one where it belongs in the layering'

  - id: skins-depend-only-on-primitives
    description: >-
      A host UI skin implements the primitive contract and theme tokens, and
      depends in production on no other first-party package.
    enforcement: required
    only:
      from: skins
      to: workspaces
      via: production
      allow:
        - to: primitives

  - id: component-libraries-only-in-skins
    description: >-
      Only a skin depends in production on a component or icon library for host
      UI; the headless core, the views and the Inspector depend on no design
      system.
    enforcement: advisory
    never:
      from: non-skins
      to: component-libraries
      via: production
```

`workspaces-depend-downward` and `every-workspace-has-a-layer` pass today; the
root workspace is outside both, as `checkLayers` excludes it today.
`skins-depend-only-on-primitives` is the structural safeguard of the
[host UI architecture proposal](host-ui-architecture.md), and the first rule we
intend to enforce on Projections itself; it passes because no skin exists yet.
Until enforcement ships, `npm run check:boundaries` holds the line for this
repository's workspaces, and it keeps checking imports against declarations,
which no rule over manifests can see. A skin's dependencies on its own component
library are external packages, so `to: workspaces` leaves them alone, and
development dependencies are outside `via`, so a skin's tests can use test
tooling. `component-libraries-only-in-skins` enforces an invariant CONTRIBUTING
states but this repository does not check ("nothing depends on a design
system"); plain `lucide`, the renderers' SVG icon data, is not a host component
library and stays outside the selector. It reports 20 violations today, which
are the dependencies the skin migration moves, so it starts `advisory`. When the
skins exist, it becomes `required`, and whatever remains is recorded as counted
exceptions; recorded today, they would read:

```yaml
exceptions:
  - item: workspace:@githubnext/projections-host
    max: 17
    reason: The headless core still holds its shadcn/ui components until they move into a skin.
  - item: workspace:@githubnext/projections-host-vscode
    max: 2
    reason: The VS Code views still render with VS Code Elements and Codicons until they move into a skin.
  - item: workspace:@githubnext/projections-inspector
    max: 1
    reason: The Inspector still depends on lucide-react directly until it moves onto the primitives.
```

Each `max` can only fall as packages move, and the file then shows the
migration's progress.

### `self-topology.rules.yaml`

These rules replace the `violations` bookkeeping in
`self-topology.comparator.yaml`, which keeps a list of violations in its
metadata today because there is nowhere to enforce rules on one extraction. The
comparator keeps only presentation.

```yaml
format: projections.rules
version: 0

selectors:
  entities:
    engine:
      description: The Engine and the comparator modules it runs.
      id:
        - crate:projections-engine
        - crate:projections-engine-verified
        - crate:projections-comparator-default
        - crate:projections-comparator-rules
        - crate:projections-rules-yaml
    renderers:
      description: Renderer packages, without the test infrastructure beside them.
      kind: npm-package
      path: 'packages/renderers/**'
      not: {path: [packages/renderers/harness, packages/renderers/testing]}
    presentation:
      description: Everything that draws a projection.
      path: ['packages/renderers/**', 'packages/host/**']
    collection:
      description: The extractors and the CLI that runs them.
      path: ['packages/extractors/**', packages/cli]
  relationships:
    reaches:
      description: Any use of another unit; containment is structure, not use.
      not: {kind: contains}

rules:
  - id: engine-has-no-host-dependencies
    description: >-
      The Engine has no filesystem, process, network, clock, randomness,
      environment or DOM dependencies, directly or through the extractor SDK.
    enforcement: required
    select: engine
    require:
      capabilities:
        none-of: [fs, sdkFs, process, sdkProcess, network, clock, random, environment, dom]

  - id: engine-json-at-the-boundary
    description: >-
      Untyped JSON (serde_json::Value) stays in the Engine's boundary modules.
    enforcement: required
    select: {id: crate:projections-engine}
    require:
      capabilityModules.jsonValue:
        subset-of: [src/main, src/parse, src/wasm]
    exceptions:
      - item: crate:projections-engine
        detail: src/pairing
        reason: >-
          Pairing selects, from a definition read as untyped JSON, the part the
          definition digest covers.
      - item: crate:projections-engine
        detail: src/review
        reason: >-
          Review classifies a comparison read as untyped JSON and returns the
          classification as JSON for the `review` operation.

  - id: renderers-stay-pure
    description: Renderers do no filesystem, process or network I/O.
    enforcement: required
    select: renderers
    require:
      capabilities:
        none-of: [fs, network, process]

  - id: presentation-never-reaches-collection
    description: >-
      Nothing that renders depends on, bundles, loads, spawns or messages an
      extractor or the CLI; presentation consumes extractions as data.
    enforcement: required
    never:
      from: presentation
      to: collection
      via: reaches
    exceptions:
      - item: npm:@githubnext/projections-renderer-gallery
        detail: npm:@githubnext/projections-cli
        via: {kind: bundles}
        reason: >-
          Build time only: the gallery's fixtures script runs the built CLI to
          generate fixtures. Nothing the gallery ships reaches the CLI.

  - id: no-dependency-cycles
    description: No units depend on each other in a cycle.
    enforcement: required
    cycles:
      via: {kind: depends-on}
```

- `engine-has-no-host-dependencies` enforces what docs/contracts.md states and
  nothing checks today ("The Engine has no filesystem, Git, process, network,
  DOM, host theme, or clock dependencies"). It passes; the Engine's `stdio`
  comes from its binary, `src/main`, and is allowed.
- `engine-json-at-the-boundary` has two violations today, `src/pairing` and
  `src/review`, each recorded by module. A third module reading untyped JSON is
  a new detail no entry matches, so it fails; typing either module makes its
  entry stale, so the step fails until the entry is removed.
- `renderers-stay-pure` passes. Its selector replaces the comparator's
  `rendererExemptions` option, and each capability is its own violation, as the
  comparator's `renderers-stay-pure:<capability>` keys are today.
- `presentation-never-reaches-collection` has one violation: the gallery's
  fixtures script reaches `packages/cli/dist` by path, which the extractor
  records as a bundle. Neither the layer table nor the boundary script records
  this edge today. The exception's `via` accepts only that bundle: a run-time
  `loads`, `spawns` or `messages` relationship between the same pair would make
  the violation unexcepted.
- `no-dependency-cycles` passes. Its violation, if one appeared, would be a
  strongly connected component, keyed by its sorted member IDs.

The three capability rules are negative, so they are only as strong as
self-topology's capability scan. Their counts above are what the scan reports;
once completeness metadata ships, they report inconclusive rather than pass
until the extractor declares capabilities complete (see
[Soundness](#soundness-completeness-and-scope)).

### `cargo-dependencies.rules.yaml`

The crate rules move from `crateRules` in `layers.mjs`. The extraction has no
paths for local crates, so the table is keyed by ID; first-party crate names are
distinctive enough that the globs read as clearly as the directories did.

```yaml
format: projections.rules
version: 0

selectors:
  entities:
    local-crates:
      description: The crates of this workspace.
      kind: package
      id: 'cargo:*:local'
  relationships:
    production:
      description: A normal or build dependency.
      kind: depends-on
      where: item.data.kinds.exists(k, k.kind != 'dev')
    development:
      description: A dependency for tests, examples and benchmarks only.
      kind: depends-on
      where: item.data.kinds.all(k, k.kind == 'dev')

tables:
  crates:
    description: >-
      The first-party crates each crate may depend on. A crate's row is the
      first whose ID matches; `development` also applies to development
      dependencies. Crates without a row are outside the rule.
    key: id
    columns: [production, development]
    rows:
      - id: cargo:projections-extractor-sdk:local
        production: [cargo:projections-engine:local]
      # Extractors use only the extractor SDK and each other; their tests may
      # check extractions with the Engine and the default comparator.
      - id: 'cargo:projections-extractor-*:local'
        production: ['cargo:projections-extractor-*:local']
        development: [cargo:projections-engine:local, cargo:projections-comparator-default:local]
      - id: cargo:projections-comparator-default:local
        production: [cargo:projections-engine:local]
      - id: cargo:projections-comparator-rules:local
        production:
          - cargo:projections-engine:local
          - cargo:projections-comparator-default:local
          - cargo:projections-rules-yaml:local
        development: ['cargo:projections-*:local']
      - id: cargo:projections-rules-yaml:local
        production: [cargo:projections-engine:local]
      - id: cargo:projections-comparator-runtime:local
      - id: 'cargo:projections-example-*:local'
        production: [cargo:projections-extractor-sdk:local]
      # The CLI runs extractors only through their public entrypoint, and
      # comparators only in the comparator runtime.
      - id: cargo:projections-cli:local
        production:
          - cargo:projections-engine:local
          - cargo:projections-comparator-runtime:local
          - cargo:projections-extractor-catalog:local
          - cargo:projections-extractor-sdk:local
          - cargo:projections-rules-yaml:local
        development: ['cargo:projections-*:local']

rules:
  - id: crates-use-public-sdks
    description: >-
      First-party crates use the same public SDKs as third parties: each
      depends only on the first-party crates its row lists.
    enforcement: required
    only:
      from: local-crates
      to: local-crates
      allow:
        - via: production
          to: {table: crates, column: production}
        - via: development
          to: {table: crates, column: [production, development]}
```

It passes today, across the 105 dependencies between local crates. Cargo records
whether a dependency is normal, build or development in the relationship's data
rather than its kind, so the two relationship selectors use one line of CEL
each; with them named, the rule itself reads like its npm counterpart.

### Other rules

- **Every public HTTP route has auth.** From the t3code exploration: over route
  entities, requiring an auth relationship or attribute. This illustrates the
  split in responsibility: the extractor emits whether a route is authenticated,
  and the rule judges it.

## Evaluator needs

The examples need four things from the evaluator beyond per-item CEL:

1. **Entity lookup.** Relationship rules judge their endpoints' `data` (a
   workspace's path, a unit's area). `only`, `never` and relationship `must`
   rules bind `from` and `to`, and `entity(id)` looks up any entity, in constant
   time.
2. **Tables.** Row lookup by first matching glob, column membership by glob, and
   `tables.<name>.row(entity)` in CEL, all checked against the table's declared
   columns when the file loads.
3. **Document rules.** Reachability for transitive `never`, strongly connected
   components for `cycles` and grouping for `one-value`, each bounded like
   comparator evaluation and each producing stable keys.
4. **Cross-projection joins (future).** Some rules join two extractions: whether
   extractors that run tools declare trust (the extractor catalog with
   self-topology's process facts), or whether every workflow action is locked (a
   workflow extraction with `actions.lock`). They need identity across schemas,
   which is an open question below.

## Surfaces

### In the projection step

- The step enforces every rule for each projection it extracts, writes the
  verification document beside the extraction in the run's artifact, and reports
  a failed verification as a failed check, separate from extraction failures.
- `inconclusive` outcomes and advisory violations are reported without failing
  the step, unless a strict setting says otherwise.
- Locally, running the same step reports the same outcomes, with human-readable
  output by default and `--json` for tooling.

### In the picture

Violations reach the renderer as item annotations. The protocol already supports
annotations with tones, and the shared kit renders them consistently alongside
change badges, so renderers don't have to invent anything new. Excepted
violations are drawn muted, with their reason in the detail card.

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
  the authoring skill teaches agents to write rules and their tests alongside
  custom projections.
- Opt-in pull request comments summarize the verification document: unexcepted
  violations first, then stale exceptions, then excepted violations, collapsed.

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
2. **Rule format and evaluator.** Define the rules schema (selectors, tables,
   the rule bodies, exceptions) and the rule tests schema, build evaluation into
   the Engine with the four outcomes, stable violation keys and concrete
   counterexamples, and add conformance vectors matching the existing Engine
   test vectors.
3. **Projection step.** Enforce rules in the projection step, match exceptions,
   write the verification document, report violations from the Action as a
   failed check, and add the command that records and pays down exceptions.
4. **First rules.** Adopt the worked examples above on this repository, and
   retire only what they replace: the layer and crate tables in `layers.mjs`
   with the checks that read them (`checkLayers` and `checkCrate`), and the
   violation bookkeeping in the self-topology comparator. The rest of
   `check-boundaries.mjs` stays, including the manifest checks no example
   covers: local `file:` and `link:` dependencies and workspace paths that
   escape the repository, forbidden package scopes, `repository.directory`, the
   renderer and browser manifest rules, and every import check.
5. **Presentation.** Add violations to the renderer annotations, the summary
   bar, the detail card and a whole-document list in the Inspector and hosted
   view.
6. **Escape hatch.** Choose Rego, GQL or Wasm rule modules based on real rules
   users couldn't express with the built-in bodies.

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
- **Cross-projection rules.** Some valuable rules span projections ("every
  service in the architecture projection has a database in the schema
  projection"). Is that in scope, and how would identity join across schemas?
- **Inputs as part of the claim.** Should a rule be able to require specific
  extraction inputs (profiles, targets), so "holds under `production`" is
  enforced rather than incidental?
- **Performance.** Graph rules on large extractions need bounds, much like the
  cost metering that bounds comparator rules today.
- **Where violations show.** Their own check run, the step summary, or
  annotations on the files the rules point at (an open question in the companion
  proposal too).
