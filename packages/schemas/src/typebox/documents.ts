import {artifactPathPattern, artifactProjectionIdPattern} from '../artifact.js'
import {
  attributionParts,
  comparisonSides,
  maxArtifactComparatorBytes,
  maxArtifactProjections,
  maxArtifactRuntimeBytes,
  maxArtifactRuntimes,
  maxBuildOutputFiles,
  maxConfigurationFiles,
  maxDiagnosticCodeLength,
  maxDiagnosticPathLength,
  maxDefinitionCatalogs,
  maxDiagnostics,
  maxDisplayNameLength,
  maxGitHubNameLength,
  maxMessageLength,
  maxNotices,
  maxPathLength,
  maxPrepareStepIds,
  maxProducerLength,
  maxRecordedConfigurationGlobs,
  maxReleaseLength,
  rendererArtifactVersion,
} from '../constants.js'
import Type, {type TSchema} from 'typebox'
import {ComparisonSchema} from './comparison.js'
import {DefinitionCatalogSchema, LocaleTag} from './definition-catalog.js'
import {DefinitionSchema, DeterminismClass, Identifier, RendererReference, ReproducibilityLevel} from './definition.js'
import {artifactRenderers} from './artifact-renderers.js'
import {ExtractionSchema} from './extraction.js'
import {annotated, Closed, define, Dictionary} from './support.js'
import {LimitationEntrySchema, NoticeEntrySchema} from './entries.js'

/** A nonempty string. */
export const NonEmpty = Type.String({minLength: 1})
const Notice = Type.String({minLength: 1, maxLength: maxMessageLength})

// Saved extraction ------------------------------------------------------------------------------------------------

const Sha256 = define('extraction-document', 'sha256', Type.String({pattern: '^[0-9a-f]{64}$'}))
const CommitSha = () => Type.String({pattern: '^(?:[0-9a-f]{40}|[0-9a-f]{64})$'})

/** The JSON Schema of a `Revision`, the saved extraction schema's `$defs/revision`. */
export const RevisionSchema = define(
  'extraction-document',
  'revision',
  Closed(
    {
      kind: Type.Enum(['commit', 'working-tree'], {description: 'A commit, or the working tree.'}),
      ref: annotated(NonEmpty, {description: 'The revision as it was named, such as `HEAD` or a branch.'}),
      commit: annotated(CommitSha(), {description: "The commit's object ID; for the working tree, the commit it is based on."}),
      dirty: Type.Boolean({description: 'Whether the working tree differs from `commit`.'}),
    },
    {
      description: 'The examined revision: a commit, or the working tree.',
      if: {properties: {kind: {const: 'commit'}}},
      then: {properties: {dirty: {const: false}}},
    },
  ),
)

/** A Git tree's object ID. */
export const TreeSha = () => Type.String({pattern: '^(?:[0-9a-f]{40}|[0-9a-f]{64})$'})
/** A repository-relative file or directory. */
export const ScopePath = () =>
  Type.String({
    minLength: 1,
    maxLength: maxPathLength,
    description: 'A repository-relative file or directory, `/`-separated, without `.` or `..` segments.',
  })

/**
 * The JSON Schema of a saved extraction's `provenance.execution`, the saved extraction schema's `$defs/execution`:
 * where the runner extracted it, how faithfully, and in what environment.
 */
export const ExecutionSchema = define(
  'extraction-document',
  'execution',
  Closed(
    {
      source: Type.Enum(['ci', 'local-in-place', 'local-git-objects', 'local-workspace', 'local-materialized'], {
        description:
          "Where it was extracted: reused from a CI artifact (`ci`), in the user's checkout (`local-in-place`), read from Git objects with nothing on disk (`local-git-objects`), in a reused workspace (`local-workspace`), or in a temporary copy (`local-materialized`).",
      }),
      fidelity: Type.Enum(['exact', 'approximate', 'stale'], {
        description:
          '`exact`; `approximate` when a toolchain extractor borrowed dependencies installed for different lockfiles; `stale` when the working tree changed while it ran.',
      }),
      tree: Type.Optional(annotated(TreeSha(), {description: 'The examined Git tree.'})),
      strategy: Type.Optional(
        Type.Enum(['fresh', 'worktree', 'clone', 'sparse'], {description: 'The workspace strategy, for a workspace or temporary copy.'}),
      ),
      prepared: Type.Optional(
        Type.Array(
          Closed({
            id: Type.String({pattern: '^[a-zA-Z0-9][a-zA-Z0-9._-]{0,99}$'}),
            key: Type.String({pattern: '^sha256:[0-9a-f]{64}$'}),
          }),
          {maxItems: maxPrepareStepIds, description: "The environment's prepare steps that applied, with their key hashes."},
        ),
      ),
      scope: Type.Optional(Type.Array(ScopePath(), {description: 'The enforced scope, when one applied.'})),
      buildOutputs: Type.Optional(
        Type.Array(Closed({path: ScopePath(), sha256: annotated(Sha256, {description: 'Lowercase SHA-256 of its bytes.'})}), {
          maxItems: maxBuildOutputFiles,
          description:
            "The files the definition's `execution.buildOutputs` matched and the extractor was given, repository-relative, with their digests when the run began. They aren't in the examined tree: an earlier build step (or a prepare step) produced them.",
        }),
      ),
      determinism: Type.Optional(DeterminismClass),
      environment: Type.Optional(
        Type.String({
          pattern: '^sha256:[0-9a-f]{64}$',
          description: "Fingerprint of the run's environment: the Projections version, `PATH` and the granted variables' values, hashed.",
        }),
      ),
      at: Type.Optional(
        Type.String({pattern: '^\\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}:\\d{2}Z$', description: 'When the run happened, in UTC.'}),
      ),
      official: Type.Optional(
        Type.Boolean({
          description:
            "True for the run the repository's own CI published, authenticated (`ci.authentication`): the commit's official extraction. False for an imported artifact nothing authenticated.",
        }),
      ),
      ci: Type.Optional(
        Closed(
          {
            repository: NonEmpty,
            run: Type.Integer({minimum: 1, maximum: Number.MAX_SAFE_INTEGER}),
            workflow: Type.Optional(NonEmpty),
            authentication: Type.Optional(
              Type.Enum(['download', 'attestation'], {
                description:
                  "How the run was established: `download` when the CLI downloaded the artifact from a run GitHub's API identified as the repository's own Projections workflow, `attestation` when an imported artifact's attestation verified and named such a run. Absent for an unauthenticated import, whose manifest alone names the run.",
              }),
            ),
          },
          {description: 'The CI run whose artifact supplied it.'},
        ),
      ),
      fetched: Type.Optional(
        Closed(
          {
            at: Type.String({
              pattern: '^\\d{4}-\\d{2}-\\d{2}T\\d{2}:\\d{2}:\\d{2}Z$',
              description: 'When the CLI downloaded the artifact with gh, in UTC.',
            }),
            now: Type.Boolean({description: 'Whether this run downloaded it, rather than finding it downloaded before.'}),
          },
          {
            description:
              "When the CLI downloaded CI's artifact holding it, so a host can say it came from the network: absent for an imported directory.",
          },
        ),
      ),
    },
    {description: 'Where and how faithfully the runner extracted it.'},
  ),
)

/**
 * The JSON Schema of a saved extraction's `provenance.configuration`, the saved extraction schema's `$defs/configuration`:
 * the files its definition's `configuration` (and its built-in extractor's own) matched at the examined revision, with
 * their digests.
 */
export const ConfigurationRecordSchema = define(
  'extraction-document',
  'configuration',
  Closed(
    {
      declared: Type.Array(ScopePath(), {
        maxItems: maxRecordedConfigurationGlobs,
        uniqueItems: true,
        description:
          "The configuration globs that applied, repository-relative and sorted: the definition's `configuration` with its built-in extractor's own. Empty when none applied.",
      }),
      files: Type.Array(
        Closed({
          path: ScopePath(),
          sha256: annotated(Sha256, {
            description:
              "Lowercase SHA-256 of its bytes with each CRLF line ending read as LF, so a checkout's line-ending conversion never reads as a change.",
          }),
        }),
        {
          maxItems: maxConfigurationFiles,
          description: 'The files the globs matched at the examined revision, repository-relative, in byte order.',
        },
      ),
    },
    {
      description:
        'The repository files that shaped the extraction without being what it describes, such as an OpenRewrite recipe. Absent from extractions saved before Projections recorded it, whose configuration is unknown: never taken for a difference.',
    },
  ),
)

/** The JSON Schema of a saved extraction's `Provenance`. */
export const ProvenanceSchema = Closed(
  {
    revision: RevisionSchema,
    extractor: Closed({
      id: NonEmpty,
      version: Type.String({
        minLength: 1,
        description:
          "A built-in extractor's identity version, which changes whenever a release changes how it writes IDs (`1` until the first such change); `unversioned` for a command extractor.",
      }),
      release: Type.Optional(
        Type.String({
          minLength: 1,
          maxLength: maxReleaseLength,
          description:
            'The Projections release whose built-in extractor produced it: its package version, so a development build records the release it was cut from. Absent for a command extractor, whose code its definition digest covers, and in extractions saved before Projections recorded it.',
        }),
      ),
    }),
    definition: DefinitionSchema,
    definitionDigest: Type.String({
      description: "`sha256:` digest of the canonical definition and its extractor's and comparator's declared sources.",
      pattern: '^sha256:[0-9a-f]{64}$',
    }),
    definitionCatalogs: Type.Optional(
      Dictionary(DefinitionCatalogSchema, {
        description:
          "The definition's catalogs (`messages/<locale>.json` beside it), by BCP 47 locale: its own text and the messages it rewords, in each language it has. Viewers word the projection from them; like `presentation`, they never keep two extractions from being compared, so they stay out of `definitionDigest`. Absent when it has none.",
        maxProperties: maxDefinitionCatalogs,
        propertyNames: LocaleTag,
      }),
    ),
    reproducibility: ReproducibilityLevel,
    limitations: Type.Optional(
      Type.Array(NonEmpty, {
        deprecated: true,
        description:
          'What the run left out or relied on, in English alone: the messages of `limitationEntries`, in the same order. Deprecated for `limitationEntries`, which v1 keeps in its place; writers write both until then, and a document has at least one of the two.',
      }),
    ),
    limitationEntries: Type.Optional(
      Type.Array(LimitationEntrySchema, {
        description:
          "The same limitations as `limitations`, in the same order: each its English and, where the CLI wrote it, its words, which hosts word in the viewer's language. Absent from extractions saved before Projections recorded it, whose `limitations` say them in English alone.",
      }),
    ),
    toolchain: Type.Optional(Dictionary(NonEmpty)),
    execution: Type.Optional(ExecutionSchema),
    configuration: Type.Optional(ConfigurationRecordSchema),
    generated: Type.Optional(
      Closed(
        {
          values: Type.Integer({minimum: 0, description: 'The concrete generated values in the extraction.'}),
          reused: Type.Integer({
            minimum: 0,
            description: 'How many reused a stored value: the same declared path, basis digest and value.',
          }),
          sources: Type.Array(Type.Enum(['local', 'ci']), {
            uniqueItems: true,
            description: 'The generation stores the reused values came from: `local`, or `ci` for values harvested from a CI artifact.',
          }),
        },
        {description: 'Generated values the extraction holds, and how many the generation store supplied.'},
      ),
    ),
  },
  {anyOf: [{required: ['limitations']}, {required: ['limitationEntries']}]},
)

/** The JSON Schema of an `ExtractionDocument`, the root of the published `extraction-document/v0.json`. */
export const ExtractionDocumentSchema = define(
  'extraction-document',
  undefined,
  Closed(
    {
      format: Type.Literal('projections.extraction'),
      version: Type.Literal(0),
      projection: Closed({id: Identifier, title: NonEmpty, renderer: RendererReference}),
      extraction: ExtractionSchema,
      provenance: ProvenanceSchema,
      digest: annotated(Sha256, {description: 'Lowercase SHA-256 of the canonical extraction bytes.'}),
    },
    {description: 'An extraction with runner-added provenance and its semantic digest.'},
  ),
)

// Saved comparison -----------------------------------------------------------------------------------------------

const Side = Type.Enum([...comparisonSides])

/**
 * The JSON Schema of one `AttributionDifference`, the saved comparison schema's `$defs/difference`: a part of what
 * produced the extractions that differs between the two sides.
 */
export const AttributionDifferenceSchema = define(
  'comparison-document',
  'difference',
  Type.Union([
    Closed(
      {
        part: Type.Literal('configuration'),
        changed: Type.Array(ScopePath(), {description: 'Configuration files on both sides whose digests differ.'}),
        added: Type.Array(ScopePath(), {description: 'Configuration files only the after extraction recorded.'}),
        removed: Type.Array(ScopePath(), {description: 'Configuration files only the before extraction recorded.'}),
      },
      {description: 'The configuration files (`provenance.configuration`) differ: changes may come from them rather than the code.'},
    ),
    Closed(
      {part: Type.Literal('identity'), before: NonEmpty, after: NonEmpty},
      {
        description:
          "The extractor's identity versions (`provenance.extractor.version`) differ: it writes IDs differently, so items may show as removed and added without changing.",
      },
    ),
    Closed(
      {part: Type.Literal('release'), before: NonEmpty, after: NonEmpty},
      {
        description:
          'The Projections releases whose built-in extractor produced the sides (`provenance.extractor.release`) differ: changes may come from the extractor rather than the code.',
      },
    ),
  ]),
)

/**
 * The JSON Schema of a saved comparison's `attribution`, the saved comparison schema's `$defs/attribution`: whether
 * what produced the two extractions, besides the code, differs.
 */
export const AttributionSchema = define(
  'comparison-document',
  'attribution',
  Closed(
    {
      status: Type.Enum(['same', 'differs', 'unknown'], {
        description:
          '`differs` when `differences` lists something; else `unknown` when a side predates provenance records (`unrecorded`); else `same`.',
      }),
      differences: Type.Array(AttributionDifferenceSchema, {
        maxItems: attributionParts.length,
        description: 'What differs, at most one entry per part, in the order configuration, identity, release.',
      }),
      unrecorded: Type.Array(Side, {
        maxItems: comparisonSides.length,
        uniqueItems: true,
        description:
          'The sides saved before Projections recorded their configuration and extractor release: whether those differ is unknown, never taken for a difference.',
      }),
    },
    {
      description:
        "Whether what produced the two extractions differs besides the code: the files that configure the extractor, its identity version and its release. The engine derives it from both sides' provenance (the `attribute` operation); informational, and recomputed whenever a saved comparison is read.",
    },
  ),
)

/**
 * The JSON Schema of a `ComparisonDocument`, the root of the published `comparison-document/v0.json`, with at most 20
 * notices.
 */
export const ComparisonDocumentSchema = define(
  'comparison-document',
  undefined,
  Closed(
    {
      format: Type.Literal('projections.comparison'),
      version: Type.Literal(0),
      before: ExtractionDocumentSchema,
      after: ExtractionDocumentSchema,
      comparison: ComparisonSchema,
      comparator: Closed({id: NonEmpty, digest: Type.String({pattern: '^sha256:[0-9a-f]{64}$'})}),
      attribution: Type.Optional(AttributionSchema),
      notices: Type.Optional(
        Type.Array(Notice, {
          deprecated: true,
          description:
            'The notices of `noticeEntries`, in English alone and in the same order. Deprecated for `noticeEntries`, which v1 keeps in its place; writers write both until then.',
          maxItems: maxNotices,
        }),
      ),
      noticeEntries: Type.Optional(
        Type.Array(NoticeEntrySchema, {
          description:
            'Informational: how the compared revisions define the projection differently (a changed definition, a projection missing at one revision), each its English and, where the CLI wrote it, its words. An `attribution` that differs, or an `unrecorded` side, leads. Not verified. Absent from comparisons saved before Projections recorded it.',
          maxItems: maxNotices,
        }),
      ),
    },
    {description: 'Two saved extractions and the comparison between them, with the comparator that produced it.'},
  ),
)

// Extractor stdin ------------------------------------------------------------------------------------------------

// CI artifact manifest -------------------------------------------------------------------------------------------

const artifact = 'artifact'
const ArtifactCommit = define(artifact, 'commit', CommitSha())
const PositiveId = define(artifact, 'id', Type.Integer({minimum: 1, maximum: Number.MAX_SAFE_INTEGER}))
const Notices = define(artifact, 'notices', Type.Array(Notice, {maxItems: maxNotices}))
const ArtifactPath = define(artifact, 'path', Type.String({pattern: '^projections/[a-zA-Z0-9][a-zA-Z0-9._-]{0,99}\\.json$'}))
const ArtifactSha256 = define(artifact, 'sha256', Type.String({pattern: '^[0-9a-f]{64}$'}))
const ProjectionId = Type.String({pattern: artifactProjectionIdPattern})
const Bounded = (maxLength: number) => Type.String({minLength: 1, maxLength})

/**
 * The JSON Schema of a `Diagnostic` in a CI artifact manifest, the artifact schema's `$defs/diagnostic`: bounded to a
 * 100-character code, 1024-character path and 4096-character message, without `entityId`.
 */
export const DiagnosticSchema = define(
  artifact,
  'diagnostic',
  Closed({
    severity: Type.Enum(['error', 'warning']),
    code: Bounded(maxDiagnosticCodeLength),
    path: Type.String({maxLength: maxDiagnosticPathLength}),
    message: Bounded(maxMessageLength),
  }),
)

/**
 * The JSON Schema of an `ArtifactSubject`, the commit a run projected: a pull request's (its number, base and head,
 * and the `revision` the job checked out, GitHub's merge commit), or a push's (its `refs/heads/` or `refs/tags/` ref
 * and commit).
 */
export const ArtifactSubjectSchema = Type.Union([
  Closed({
    kind: Type.Literal('pull-request'),
    number: PositiveId,
    base: ArtifactCommit,
    head: ArtifactCommit,
    revision: ArtifactCommit,
  }),
  Closed({
    kind: Type.Literal('push'),
    ref: Type.String({pattern: '^refs/(?:heads|tags)/[^\\u0000-\\u001f\\u007f]{1,250}$'}),
    revision: ArtifactCommit,
  }),
])

/**
 * A manifest's projection entries, given the paths its documents may have: an extraction at `extractionPath` (with its
 * verification at `verificationPath`); or, with no document, why there is none: `not-produced` when the projection's
 * build outputs weren't produced in the run, `error` when it failed.
 */
function artifactProjection<E extends TSchema, V extends TSchema, C extends Record<string, TSchema>>(
  extractionPath: E,
  verificationPath: V,
  extra: C,
) {
  return Type.Union([
    Closed({
      id: ProjectionId,
      status: Type.Literal('extracted'),
      path: extractionPath,
      ...extra,
      sha256: ArtifactSha256,
      notices: Type.Optional(Notices),
      verification: Type.Optional(
        Type.Union(
          [
            Closed({path: verificationPath, sha256: ArtifactSha256, enforcement: Type.Enum(['pass', 'warn', 'fail'])}),
            Closed({enforcement: Type.Literal('fail'), diagnostics: Type.Array(DiagnosticSchema, {minItems: 1, maxItems: maxDiagnostics})}),
          ],
          {
            description:
              "When the projection has structural rules: its verification document (`projections.verification`), what enforcing them found in this extraction, and its enforcement; or why they couldn't be enforced.",
          },
        ),
      ),
    }),
    Closed({
      id: ProjectionId,
      status: Type.Enum(['not-produced', 'error'], {
        description:
          "`not-produced` when the projection's declared build outputs (`execution.buildOutputs`) weren't in the checkout, because nothing in this run produced them; `error` when it failed.",
      }),
      title: Type.Optional(Bounded(maxDisplayNameLength)),
      diagnostics: Type.Array(DiagnosticSchema, {minItems: 1, maxItems: maxDiagnostics}),
      notices: Type.Optional(Notices),
    }),
  ])
}

/**
 * The JSON Schema of an `ArtifactProjection` in a version 0 manifest: an extraction at `projections/<id>.json`, its
 * verification beside it; or, with no document, why there is none.
 */
export const ArtifactProjectionV0Schema = artifactProjection(ArtifactPath, ArtifactPath, {})

/** A manifest of `version`, whose projection entries are `projection`: the producer, repository, run, subject and `trust`. */
function artifactManifest<V extends 0 | 1 | 2 | 3, P extends TSchema, C extends Record<string, TSchema>>(
  version: V,
  projection: P,
  extra: C,
) {
  return Closed(
    {
      format: Type.Literal('projections.artifact'),
      version: Type.Literal(version),
      protocolVersion: Type.Literal(0),
      producer: Closed({cli: Bounded(maxProducerLength), action: Type.Optional(Bounded(maxDisplayNameLength))}),
      repository: Closed({
        provider: Type.Literal('github'),
        id: PositiveId,
        owner: Bounded(maxGitHubNameLength),
        name: Bounded(maxGitHubNameLength),
      }),
      run: Closed({id: PositiveId, attempt: PositiveId}),
      subject: ArtifactSubjectSchema,
      trust: Type.Boolean({
        description: 'Whether the workflow author passed `--trust`, allowing extractors that run repository code.',
      }),
      projections: Type.Array(projection, {maxItems: maxArtifactProjections}),
      ...extra,
    },
    {
      description:
        'projections.artifact.json at the root of the `projections` Actions artifact: what one workflow run projected, and the full-byte SHA-256 of every document it uploaded.',
    },
  )
}

/**
 * The JSON Schema of a version 0 `ArtifactManifest`, the root of the published `artifact/v0.json`: the producer,
 * repository, run, subject and `trust`, and at most 60 projections. Still read for older runs.
 */
export const ArtifactManifestV0Schema = define(artifact, undefined, artifactManifest(0, ArtifactProjectionV0Schema, {}))

/** A version 1 manifest's definitions, the root's included, published as `artifact/v1.json`. */
const defineV1 = <T extends TSchema>(name: string | undefined, schema: T) => define(artifact, name, schema, 1)
const ExtractionPath = defineV1('extraction-path', Type.String({pattern: artifactPathPattern('extraction', 1)}))
const VerificationPath = defineV1('verification-path', Type.String({pattern: artifactPathPattern('verification', 1)}))

/**
 * The JSON Schema of an `ArtifactProjection`: an extraction at `projections/<id>.json`, its verification at
 * `verifications/<id>.json`; or, with no document, why there is none.
 */
const ArtifactProjectionV1Schema = artifactProjection(ExtractionPath, VerificationPath, {})

/**
 * The JSON Schema of an `ArtifactManifest`, the root of the published `artifact/v1.json`: version 0's, with each
 * document role in its own directory (`projections/<id>.json`, `verifications/<id>.json`), so no two documents share
 * a path and every projection ID fits.
 */
export const ArtifactManifestV1Schema = defineV1(undefined, artifactManifest(1, ArtifactProjectionV1Schema, {}))

const comparatorPath = Type.String({
  maxLength: maxPathLength,
  pattern: '^(?![A-Za-z]:)(?:(?!\\.{1,2}/)[^/\\\\\\u0000]+/)*(?:[^/\\\\\\u0000]*\\.)?comparator\\.ya?ml$',
  description: 'Resolved repository-relative path, the key in comparators. Never used as an archive path.',
})
/** A version 2 extraction references its custom comparator by repository path. */
const ArtifactProjectionV2Schema = artifactProjection(ExtractionPath, VerificationPath, {comparator: Type.Optional(comparatorPath)})
const project = Type.Optional(
  Type.String({
    maxLength: maxPathLength,
    description: 'Nested project directory used in definition digests. Omitted at the repository root.',
  }),
)
const comparators = Type.Array(
  Closed({path: comparatorPath, sha256: ArtifactSha256, bytes: Type.Integer({minimum: 0, maximum: maxArtifactComparatorBytes})}),
  {maxItems: maxArtifactProjections},
)
/** Version 2 stores one copy of each distinct comparator at comparators/<sha256>.yaml. */
export const ArtifactManifestV2Schema = define(
  artifact,
  undefined,
  artifactManifest(2, ArtifactProjectionV2Schema, {project, comparators}),
  2,
)

const {rendererPath, ArtifactRendererSchema} = artifactRenderers(artifact, ArtifactSha256, DiagnosticSchema)
/** A version 3 extraction references its custom comparator and its custom renderer by repository path. */
export const ArtifactProjectionSchema = artifactProjection(ExtractionPath, VerificationPath, {
  comparator: Type.Optional(comparatorPath),
  renderer: Type.Optional(rendererPath),
})
/**
 * Version 3 also stores one copy of each distinct renderer file, named by its SHA-256 (`renderers`, and the shared
 * `runtimes` they were built against).
 */
export const ArtifactManifestSchema = define(
  artifact,
  undefined,
  artifactManifest(rendererArtifactVersion, ArtifactProjectionSchema, {
    project,
    comparators,
    runtimes: Type.Array(
      Closed({
        name: Type.Enum(['sdk', 'react']),
        sha256: ArtifactSha256,
        bytes: Type.Integer({minimum: 0, maximum: maxArtifactRuntimeBytes}),
        sdk: Bounded(maxProducerLength),
      }),
      {maxItems: maxArtifactRuntimes},
    ),
    renderers: Type.Array(ArtifactRendererSchema, {maxItems: maxArtifactProjections}),
  }),
  rendererArtifactVersion,
)
