# Derived values

Status: **proposed.** This describes an intended contract, not implemented
behavior. [Decision 0052](../../.decisions/0052-derived-values.md) proposes a
separate extraction-level class for deterministic values that restate other
facts.

## Settled decisions this touches

- [0004](../../.decisions/0004-one-engine.md): the Engine supplies the same
  semantics to native and Wasm hosts.
- [0005](../../.decisions/0005-separate-layers.md): extractors declare facts,
  the Engine judges them, and renderers and hosts present the result.
- [0012](../../.decisions/0012-additive-schemas.md): schema additions are
  optional and additive within a major version.
- [0021](../../.decisions/0021-built-ins-from-public-parts.md): the Helm
  built-in remains a composition of public parts.
- [0045](../../.decisions/0045-extractions-combine-within-one-extractor.md): no
  extractor depends on another extraction; a derived declaration carries no
  cross-extractor reference.
- [0046](../../.decisions/0046-layout-from-meaning.md): built-in layout follows
  extraction meaning and renderer options, not saved positions.

## Why

A derived value is deterministic and fully computed from another fact. Its
difference carries no information of its own, although showing the old and new
values can help explain a change. The source might be another field, another
item, or a fact outside the extraction.

This is different from
[volatile data](../contracts/extractions.md#volatile-data), which can vary
between runs on the same revision. It is also different from a
[generated value](generated-values.md): generated wording cannot reliably be
compared directly, so a recorded basis judges changes and enables cached
generations to be reused. A deterministic value needs neither a basis nor a
generation store. A definition's
[`presentation.versionAttributes`](../contracts/definitions.md) instead guides
sweep ranking for meaningful version content; it changes neither the extraction
nor the comparison or picture.

In a 60-day sweep of five dependency-free Helm charts, every revision touching a
chart made every resource appear changed. A documentation-only change drew five
Modified cards containing only chart-label bumps. In another chart, one real
ClusterRole change was surrounded by ten other Modified cards, including a
Deployment whose checksum moved. These stamps are deterministic, so the
extractor's existing `(differs on every render)` replacement does not catch
them.

## 1. Declaration and validation

An extraction may carry a top-level `derived` list alongside `volatile`.
Illustratively:

```json
"derived": [
  {"collection": "entities", "kinds": ["resource"], "path": "/data/values/metadata.labels[helm.sh~1chart]"}
]
```

Like `volatile`, each entry has a `/data/` JSON pointer, an optional
`collection` (`entities` by default, or `relationships`), and an optional
nonempty list of unique `kinds` (all kinds when omitted). RFC 6901 escaping and
whole-segment `*` matching follow volatile paths. A declaration covers the value
at its path, not its surrounding structure. It has no `tolerance`, `generated`,
or `basis`: no source pointer is recorded or followed.

IDs, kinds, labels, relationship endpoints, `previousIds`, and any data used for
matching must never be derived. The `/data/` restriction excludes the structural
identity fields, but a custom comparator can also use data in matching;
enforcing that prohibition needs care (see open questions).

Proposed validation mirrors `volatile`: at most 256 declarations; reject invalid
or non-`/data/` pointers (`invalid-derived-path`), duplicate kinds
(`duplicate-kind`), duplicate collection/kinds/path declarations
(`duplicate-derived`), and excess entries (`derived-limit`). Reject unknown
fields, including tolerance and basis, and report a JSON pointer to the
offending declaration. Normalize the default collection, sort kinds and
declarations as for `volatile`, and omit an empty list. A declaration applies to
matching items in its own collection and kinds; it does not change matching or
identity.

## 2. Comparison and bytes

For an exact or declared one-to-one pair, declarations from either extraction
apply to that side's item kind, symmetrically in both comparison directions.
When a concrete derived value differs, including presence on only one side, the
comparison retains the path and its classification. The before and after
extractions retain the values so a renderer can show both. If every content
difference is derived, the pair is `unchanged`, not `modified`, and is still
listed, as a within-tolerance volatile difference is today. It is not counted as
a modification or placed in a change step solely for that difference. A declared
rename still follows the existing identity-change rules; additions, removals,
splits and merges retain their existing statuses and are not suppressed. A
non-derived content difference still makes the pair modified.

For example, the intended comparison output could extend the existing `varied`
entry with a distinct marker:

```json
{"id": "resource:shop", "collection": "entities", "before": ["resource:shop"],
 "after": ["resource:shop"], "status": "unchanged", "correspondence": "exact",
 "varied": [{"path": "/data/values/metadata.labels[helm.sh~1chart]", "within": true, "derived": true}]}
```

The marker distinguishes a deterministic derived difference from run-to-run
variation; it does not assert a tolerance or a basis. The precise output and
summary accounting are open below. Every comparator and comparison validation
must preserve these entries, even on a pair with a real change. Comparators
cannot hide a difference by reclassifying it, and reversing the inputs preserves
the judgment.

If a ConfigMap's actual content changes, it is Modified on its own card. A
Deployment whose only difference is the resulting `checksum/config` is not
Modified. No dependency graph, cross-item basis, or special cross-item tracing
is needed. If the ConfigMap change is itself only a derived chart stamp, it too
is unchanged with a visible derived difference.

Canonical bytes include both normalized `derived` declarations and the ordinary
data values they describe. Thus a changed derived value changes the extraction
digest even when it does not change an item's comparison status. Extractions
without `derived` retain their existing bytes and digest. Derived does not
excuse variation between repeated extractions of the same revision: `vary` and
`check` should still report a deterministic value that changes between runs,
rather than treating it as within volatile tolerance.

## 3. Overlaps

The following conservative rules are proposed for overlapping concrete paths,
including ancestor and descendant paths, and declarations whose collection and
kinds can overlap:

- Within one extraction, reject a `derived` declaration that overlaps a
  `volatile` declaration, a generated value, or a generated basis. This prevents
  one extraction from assigning incompatible semantics to the same data.
- Across two valid extractions, declarations can differ. If derived on one side
  overlaps volatile or generated on the other, apply the existing volatile or
  generated judgment, not derived suppression. A generated basis remains
  protected and is judged through its generated value. This preserves the
  stricter existing judgment and works the same in reverse.
- `versionAttributes` is a definition-level sweep hint, not an extraction
  declaration. A derived difference stays visible but is not a counted change
  regardless of this hint; an ordinary version difference follows the existing
  ranking rules. The hint cannot promote a derived difference to Modified or
  suppress an ordinary comparison change.

How to detect all overlaps with wildcard paths and data used for matching, and
how to report conflicts when reading older artifacts, remain open.

## 4. Presentation

Renderers and hosts show derived differences in muted, neutral treatment with a
kit-owned **Derived** label, not a Modified badge. Both old and new values
remain inspectable even when the item also has a real change. A renderer may
fold repeated differences into a summary such as “5 resources: chart 2.5.2 →
2.5.3”, with a way to inspect the individual values. Folding is presentation,
not a counted comparison group: today's groups contain actual changes, never
unchanged items. Changes-only views must not silently make the derived details
inaccessible.

No source is recorded, so the UI must not claim which fact caused a particular
difference. A checksum can change because a Secret that Projections does not
extract changed. It still appears only as a muted, uncounted difference; this is
the accepted trade-off for having no basis. Authors should declare a path
derived only when that trade-off is appropriate.

## 5. First user: Helm

With `helm` input, `kubernetes-resources` declares Helm's `helm.sh/chart`
labels, including pod-template labels, and `checksum/*` pod annotations as
derived. This is specific to Helm input, not a rule for every Kubernetes
manifest. `app.kubernetes.io/version` is the application's version and stays an
ordinary, counted change. Helm rendering, trust, and the existing double-render
handling of nondeterministic values remain unchanged.

The extractor flattens Kubernetes fields into keys in `data.values`, such as
`metadata.labels[helm.sh/chart]`. RFC 6901 escapes the slash in an exact key, as
in the example above. A whole-segment `*` cannot select just the `checksum/`
prefix inside a flattened key; selecting those annotations without also
selecting unrelated fields is an open design question, not a supported pointer
in this proposal.

## Open questions and follow-ups

1. How should the Helm extractor declare all `checksum/*` annotations over
   flattened keys without broadening the public pointer grammar or masking
   unrelated annotations? How are mixed Helm and `paths` inputs scoped?
2. How can validation prohibit derived data used by custom matching rules,
   including across revisions, without rejecting unrelated valid comparisons?
3. Should derived entries use `varied` with a separate marker, as illustrated,
   or a separate additive comparison field? How should summaries distinguish
   derived differences from volatile variation without counting them as changes?
4. How should wildcard and ancestor overlaps be diagnosed, particularly when a
   new declaration meets an older artifact's volatile or generated basis?
5. How should changes-only views and text or agent surfaces expose folded
   derived details without treating them as Modified?
6. Which other built-ins should declare derived paths? Lockfile integrity hashes
   and signatures that restate a constant are candidates only; assess their
   semantics and the unseen-source trade-off before declaring either.
