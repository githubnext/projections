# Derived values

Status: **decided; not implemented.** The contract below records
[Decision 0056](../../.decisions/0056-derived-values.md). Exact visuals return
to the owner before anything ships.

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

An extraction carries a top-level `derived` list alongside `volatile`. For
example, a Kubernetes resource's chart label can be declared at its data path:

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
matching must never be derived. A definition whose identity or matching rules
use a derived path is invalid. Validation checks the definition's matching and
identity rules against its extraction declarations and reports the offending
path.

Validation mirrors `volatile`: at most 256 declarations; reject invalid or
non-`/data/` pointers (`invalid-derived-path`), duplicate kinds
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
comparison retains the path and its classification in a separate additive
`derived` field on the change. The before and after extractions retain the
values so a renderer can show both. For example:

```json
{"id": "resource:shop", "collection": "entities", "before": ["resource:shop"],
 "after": ["resource:shop"], "status": "unchanged", "correspondence": "exact",
 "derived": [{"path": "/data/values/metadata.labels[helm.sh~1chart]"}]}
```

If every content difference is derived, the pair is `unchanged`, not `modified`,
and is still listed. It is not counted as a modification or placed in a change
step solely for that difference. A declared rename still follows the existing
identity-change rules; additions, removals, splits and merges retain their
existing statuses and are not suppressed. A non-derived content difference still
makes the pair modified. `varied` remains for volatile differences only.
Summaries distinguish derived differences from values that “differ on every
render”; neither label describes the other class. Every comparator and
comparison validation preserves derived entries, including on a pair with a real
change. Comparators cannot hide a difference by reclassifying it, and reversing
the inputs preserves the judgment.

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

Extraction validation warns when two derived declarations overlap by collection,
kinds, and path, naming both declarations. This includes wildcard, ancestor, and
descendant path overlaps. Comparison validation also warns and names both
declarations when a derived declaration from the before artifact overlaps one
from the after artifact, including an exact repeated declaration. Warnings do
not discard values or silently choose a declaration.

Extraction validation rejects a derived path that overlaps a volatile value, a
generated value, or a generated basis within the same extraction. Across
artifacts, when a derived declaration overlaps a volatile or generated
declaration, the existing volatile or generated judgment takes precedence over
derived suppression. A generated basis remains protected and is judged through
its generated value. These rules work the same in reverse.

- `versionAttributes` is a definition-level sweep hint, not an extraction
  declaration. A derived difference stays visible but is not a counted change
  regardless of this hint; an ordinary version difference follows the existing
  ranking rules. The hint cannot promote a derived difference to Modified or
  suppress an ordinary comparison change.

## 4. Presentation

Changes-only views fold derived-only items into a summary line such as “5
resources: chart 2.5.2 → 2.5.3”. Text and agent views list derived differences
under their own heading. These surfaces distinguish derived differences from
volatile values that “differ on every render”. Exact visuals, including the kit
label and muted treatment, return to the owner before anything ships. Folding is
presentation, not a counted comparison group: today's groups contain actual
changes, never unchanged items.

No source is recorded, so the UI must not claim which fact caused a particular
difference. A checksum can change because a Secret that Projections does not
extract changed. It still appears only as a muted, uncounted difference; this is
the accepted trade-off for having no basis. Authors should declare a path
derived only when that trade-off is appropriate.

## 5. First user: Helm

With `helm` input, `kubernetes-resources` declares Helm's `helm.sh/chart` labels
and pod-template `checksum/*` annotations derived only on objects that came from
that Helm render. The declarations never apply to plain manifests read alongside
Helm-rendered objects in the same extraction. `app.kubernetes.io/version` is the
application's version and stays an ordinary, counted change. Helm rendering,
trust, and the existing double-render handling of nondeterministic values remain
unchanged.

The extractor flattens Kubernetes fields into keys in `data.values`, such as
`metadata.labels[helm.sh/chart]`. RFC 6901 escapes the slash in an exact key, as
in the example above. The implementation must preserve whether an object came
from Helm or a plain manifest so that a Helm declaration cannot mask the latter.

## Future candidates, not declarations

Helm is the first built-in use in Decision 0056. No other built-in extractor is
in scope to declare a derived path now. These are future possibilities, not
commitments. The current built-ins include dependency graphs, Kubernetes
resources, Terraform resources, schemas, code statistics, and repository maps.
Their primary extracted facts must not be reclassified merely because an
extractor computes them.

“Clearly derived” below means the value is an exact, deterministic restatement
of a source fact that the same extraction already represents. “Borderline” means
the value may carry independent evidence, security meaning, identity, external
state, or nondeterminism. Before any declaration, evidence should show the
transformation is deterministic for pinned inputs and tools, identify where the
source fact appears in the same extraction, demonstrate that suppressing the
value does not hide a real change, and exercise the case where the source is
absent. For borderline cases, also establish why the field is not an independent
integrity, provenance, identity, or compatibility signal.

| Area and possible value                                                                 | Example: derived from                                                                         | Assessment                                                                                                                                                   | Evidence needed before declaring                                                                                                                                       |
| --------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Kubernetes Helm chart stamps (first use)                                                | Chart name and version to `helm.sh/chart`; rendered ConfigMap to `checksum/config`            | Clearly derived when the chart or source resource is extracted; an unseen Secret is the accepted trade-off                                                   | Reproducible Helm render; show the chart stamp is not the application version; confirm only Helm-origin objects are covered                                            |
| Existing workspace dependency extractor: package integrity fingerprints                 | Lockfile tarball integrity for `@acme/core@2.4.0` to its `data.integrity` fingerprint         | Borderline: at the same name and version, a changed digest can reveal replaced or compromised bytes; Yarn cache checksums also depend on cache-key semantics | Pin package-manager/hash algorithms; test same-version/different-bytes and cache-key changes; prove package bytes are otherwise represented if suppression is intended |
| Dependency lockfiles: resolved tarball URLs                                             | Package name and version to `https://registry.npmjs.org/foo/-/foo-1.2.3.tgz`                  | Borderline: a different host, registry, or tarball can be a meaningful source change                                                                         | Test the same package/version from two hosts and two artifacts; prove URL normalization preserves source and trust information                                         |
| Existing Cargo, Go, and Python dependency views: lockfile hashes                        | Cargo package checksum, Go `go.sum` entry, or a hash-pinned requirement to a resolved package | Borderline: these hashes attest content and can change independently of the version graph                                                                    | Inspect exactly what each built-in reads and emits; test a digest change with the same version and determine whether users need it as a supply-chain signal            |
| Existing Mix dependency reader: Hex lock tuple checksums                                | A locked Hex package tuple's inner or outer checksum to the package version/source            | Borderline: lock tuples can carry placeholder or content-checking values                                                                                     | Verify current lockfile formats and parser semantics; compare against the exact package content and establish whether the checksum can signal a real change            |
| Existing SQL DDL/migration paths: migration checksums                                   | Migration file contents to a Flyway, Liquibase, or supported lock checksum                    | Borderline: a checksum detects edits to migration text and may be the only evidence of an edit                                                               | Show the migration is separately extracted and that checksums add no independent execution or integrity meaning                                                        |
| Existing Terraform infrastructure/module extractors: provider lock hashes               | A provider version and package bytes to `.terraform.lock.hcl` hashes                          | Borderline: hashes pin provider distribution bytes; a same-version change can be security-relevant                                                           | Confirm the built-in reads that lockfile; test same-version hash changes, platforms, and provider source changes                                                       |
| Existing OpenAPI/GraphQL/schema extractors: rendered documentation or generated clients | An OpenAPI or GraphQL schema to a generated reference page or client API                      | Clearly derived only when generated output exactly restates extracted schema facts; generated client behavior may add semantics                              | Pin generator version/options; compare emitted declarations with extracted schema; test custom templates, extensions, and unsupported schema features                  |
| Generated-code output checksums                                                         | A protobuf, ORM, or codegen input to a generated file's checksum                              | Clearly derived only when the generated file and its source schema are both represented and generation is reproducible                                       | Pin compiler, plugins, options, and environment; show source facts cover the output and manual edits are rejected or detected                                          |
| Bundle and asset hashes                                                                 | An asset's bytes to a content hash such as `app.8d31.js`                                      | Clearly derived if the same asset content is already represented; otherwise the hash is the only visible change                                              | Verify exact byte-to-name mapping and deterministic builds; compare a change visible in both source and output and one present only in output                          |
| SBOM digests                                                                            | An SBOM document's canonical content to its digest                                            | Clearly derived if the complete SBOM is extracted; otherwise only a compact digest is available                                                              | Fix canonicalization and scope; show every digest input is represented and test additions/removals and source-absent cases                                             |
| Source-map and build IDs                                                                | A generated bundle/map to a source-map identifier or build ID                                 | Borderline: IDs may include timestamps, environment, or commit identity and can aid provenance                                                               | Demonstrate stable deterministic inputs, document included metadata, and show that the ID is not the only link to the exact artifact                                   |
| Kustomize hashed ConfigMap/Secret names                                                 | ConfigMap or Secret content to a generated name suffix, such as `config-7b8m2`                | Borderline and identity-ineligible as currently modeled: the suffix is part of the Kubernetes resource name and therefore matching identity                  | First prove a stable semantic identity can be retained without deriving an ID or hiding a rename; compare content changes and collisions                               |
| Argo CD or Flux rendered application manifests                                          | Pinned source, values, and rendering configuration to desired-state manifests                 | Borderline: remote sources, plugins, live state, and controller metadata may affect output                                                                   | Pin every source and renderer; separate desired output from observed status; show which source fields the same extraction captures                                     |
| Terraform/OpenTofu plan metadata                                                        | Configuration, state, and provider result to plan IDs, fingerprints, or generated addresses   | Borderline: planned actions are the primary meaning and must remain counted                                                                                  | Identify metadata-only paths; compare plan output with resource-level changes and test provider/state-only changes                                                     |
| Pulumi stack outputs                                                                    | Program, stack configuration, and provider state to an output digest or computed ID           | Borderline: outputs can contain live cloud facts, secrets, and state-dependent values                                                                        | Establish deterministic offline inputs, secret handling, and whether outputs repeat facts already extracted from resources                                             |
| CDK/CloudFormation synthesis                                                            | Construct paths to logical-ID hashes; asset bytes to asset hashes                             | Mixed: asset hashes can be clearly derived; logical IDs are identity-ineligible and may encode compatibility-sensitive paths                                 | Pin synthesis tools; prove the asset source is extracted; show logical IDs remain identity, not derived content                                                        |
| Bazel/Nix build outputs                                                                 | Declared inputs and toolchain to action keys, store paths, or output hashes                   | Borderline: hashes can evidence reproducibility or a different binary even when source facts match                                                           | Rebuild twice with pinned inputs; test undeclared environment and toolchain effects; show the binary content is otherwise represented                                  |
| Docker image tags and digests                                                           | A tag to a resolved image digest, such as `api:2.4` to `sha256:…`                             | Borderline: tags are mutable; a changed digest at the same tag is a real image change, not a redundant version stamp                                         | Test mutable-tag and immutable-tag cases; prove the image's content or provenance is represented elsewhere                                                             |
| Flyway/Liquibase checksums                                                              | Migration SQL to a migration-history checksum                                                 | Borderline: the checksum may be the only indication that an applied migration was edited                                                                     | Extract migration text and history separately; test changed SQL with unchanged version and explain operational consequences                                            |
| Gradle/Maven locks and version catalogs                                                 | Dependency coordinates and selected version to a lock entry or artifact hash                  | Borderline: selection may restate the version, while checksums attest artifact bytes                                                                         | Separate version-derived fields from content hashes; exercise same-version artifact changes and catalog overrides                                                      |
| Go `go.sum`, Cargo lock, Python hash-pinned requirements                                | Module/version to a checksum line, such as `example.com/lib v1.2.0 h1:…`                      | Borderline: package integrity can be an independent supply-chain fact                                                                                        | Establish the hash algorithm, source and package bytes; test same-version hash changes and verify whether the graph already captures them                              |
| iOS/Android builds                                                                      | Resource table to a generated resource ID; signing/build configuration to a build number      | Borderline: IDs and build numbers can affect app compatibility or release identity                                                                           | Pin build tools and numbering inputs; preserve runtime-visible resource identity; test collisions and version-policy changes                                           |
| Web bundlers                                                                            | Chunk content to `[contenthash]`; source map to a generated debug ID                          | Clearly derived for a deterministic content hash when chunk bytes are also represented; debug IDs can include extra inputs                                   | Pin bundler and plugins; verify byte-level determinism and input coverage; test source-only and environment-only changes                                               |
| Signed artifacts or signatures that restate a constant                                  | A constant field or artifact to a generated signature value                                   | Borderline: signatures convey signer, key, timestamp, or trust, not just the signed content                                                                  | Specify signature determinism and metadata; preserve verification/provenance meaning; prove the signed payload is separately represented                               |

The list is a survey for future investigation. It does not declare any of these
paths, broaden the built-in extractors' scope, or commit to supporting the named
ecosystems and frameworks.

## Remaining review

The exact visual design for renderer and host presentation is still open. Return
the label, muted treatment, summary folding, and detail affordance to the owner
for review before any implementation ships.
