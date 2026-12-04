// The documents the CLI prints with `--json` (or writes with `--output`), each published as `cli/<name>/v0.json`.
// Every document but `validate`'s carries `format` (its kind) and `version`. Objects are closed, so a field the CLI
// adds fails `packages/cli/test/json-output.test.mjs` until it is declared here.
//
// Extension points: a shape another change will grow is its own `$defs` entry, so that change edits one place:
// a sweep cell's status (`cli/sweep#/$defs/cellStatus`), a swept projection with its tally (`cli/sweep#/$defs/projection`,
// which is also what a streamed sweep prints per projection), the sweep's notes (`cli/sweep#/$defs/note`) and
// adopt's notes (`cli/adopt#/$defs/note`).
import Type, {type Static, type TProperties, type TSchema} from 'typebox'
import {DefinitionSchema, Identifier, RendererReference} from './definition.js'
import {ComparisonDocumentSchema, ExtractionDocumentSchema, RevisionSchema} from './documents.js'
import {annotated, Closed, define, Dictionary} from './support.js'

const Count = Type.Integer({minimum: 0, maximum: Number.MAX_SAFE_INTEGER})
const Nullable = <T extends TSchema>(schema: T, options: {description?: string} = {}) => Type.Union([schema, Type.Null()], options)
const Sha256Digest = Type.String({pattern: '^sha256:[0-9a-f]{64}$'})
/** A value the CLI passes through from another component without shaping it here. */
const Passed = (description: string) => Type.Unknown({description})

/** A CLI document's kind and version: `format` names it, `version` is its major version. */
function Document<F extends string, P extends TProperties>(format: F, properties: P, options: {description: string}) {
  return Closed({format: Type.Literal(format), version: Type.Literal(0), ...properties}, options)
}

// Errors ---------------------------------------------------------------------------------------------------------

/** One problem the engine or runner found: where (`path`, a JSON pointer or file), and what. */
export const CliDiagnosticSchema = define(
  'cli/error',
  'diagnostic',
  Closed(
    {
      severity: Type.Enum(['error', 'warning']),
      code: Type.String(),
      path: Type.String({description: 'A JSON pointer into the extraction, or empty.'}),
      message: Type.String(),
      entityId: Type.Optional(Type.String({description: 'The entity the problem is about, when there is one.'})),
    },
    {description: 'One problem the engine or runner found.'},
  ),
)

/** The JSON Schema of a failure report, `cli/error#/$defs/report`: a `projections.error` document's `error`, and a failed `check` step's. */
export const CliErrorReportSchema = define(
  'cli/error',
  'report',
  Closed(
    {
      code: Type.Enum(['TRUST_REQUIRED', 'EXTRACTOR_FAILED', 'INVALID_EXTRACTION', 'INVALID_INPUT', 'ERROR']),
      message: Type.String(),
      hint: Type.Optional(Type.String({description: 'What to do next.'})),
      diagnostics: Type.Array(CliDiagnosticSchema),
      stderr: Type.Optional(Type.String({description: "A failed extractor's standard error, for `EXTRACTOR_FAILED`."})),
    },
    {description: 'What failed (a stable code), where, the evidence and what to do next.'},
  ),
)

/** The JSON Schema of `projections.error`, what a command run with `--json` or `--output` prints when it fails. */
export const CliErrorSchema = define(
  'cli/error',
  undefined,
  Document(
    'projections.error',
    {error: CliErrorReportSchema},
    {description: 'What a command run with `--json` or `--output` prints to stdout when it fails, besides its message on stderr.'},
  ),
)

// Definitions ----------------------------------------------------------------------------------------------------

/** An invalid definition file's diagnostic: its code, the file and the line and column of the problem. */
export const DefinitionDiagnosticSchema = define(
  'cli/list',
  'definitionDiagnostic',
  Closed({
    code: Type.String(),
    severity: Type.Enum(['error', 'warning']),
    message: Type.String(),
    path: Type.String({description: 'The definition file, relative to the repository.'}),
    location: Closed({path: Type.String(), line: Count, column: Count}),
    pointer: Type.Optional(Type.String({description: 'A JSON pointer to the invalid value, when the error names one.'})),
  }),
)

/** A definition file that doesn't load: its ID when it has a readable one, its path and why. */
export const InvalidDefinitionSchema = define(
  'cli/list',
  'invalidDefinition',
  Closed({
    id: Nullable(Type.String(), {description: "The file's `id`, when it has a readable one."}),
    path: Type.String(),
    diagnostics: Type.Array(DefinitionDiagnosticSchema),
  }),
)

/** The JSON Schema of `projections.list`, what `projections list --json` prints. */
export const CliListSchema = define(
  'cli/list',
  undefined,
  Document(
    'projections.list',
    {
      revision: annotated(RevisionSchema, {description: 'The revision whose definitions are listed.'}),
      projections: Type.Array(
        Closed({
          id: Identifier,
          title: Type.String(),
          renderer: RendererReference,
          requiresTrust: Type.Boolean({description: 'Whether its extractor runs repository code.'}),
          rendererRequiresTrust: Type.Boolean({description: 'Whether its custom renderer needs explicit trust.'}),
          definition: DefinitionSchema,
        }),
      ),
      invalid: Type.Array(InvalidDefinitionSchema),
      defaults: Type.Boolean({
        description: 'Whether the projections are the built-in defaults, because the working tree defines none of its own.',
      }),
    },
    {description: 'The projections a revision defines, read without running anything (`projections list --json`).'},
  ),
)

// Explore --------------------------------------------------------------------------------------------------------

/** Something a candidate needs before it can run, such as an install. */
export const CandidateNeedSchema = define(
  'cli/explore',
  'need',
  Closed({kind: Type.Enum(['configuration', 'install']), message: Type.String()}),
)

/** The JSON Schema of one explore candidate, `cli/explore#/$defs/candidate`: a built-in projection that applies, as a trial definition. */
export const CandidateSchema = define(
  'cli/explore',
  'candidate',
  Closed(
    {
      id: Identifier,
      title: Type.String(),
      description: Type.String(),
      extractor: Identifier,
      schema: Type.String({description: 'The domain schema its extractions use, such as `graph/v0`.'}),
      renderer: Type.String(),
      requiresTrust: Type.Boolean(),
      basis: Closed(
        {
          pattern: Type.Optional(Type.String({description: 'The detection pattern that matched; absent for a candidate named by ID.'})),
          named: Type.Optional(Type.Literal(true, {description: '`adopt` named the built-in extractor; explore did not propose it.'})),
          count: Count,
          examples: Type.Array(Type.String()),
          file: Type.Optional(Type.String({description: 'The one file or manifest a per-file candidate reads.'})),
          skipped: Type.Optional(annotated(Count, {description: 'Files `.gitattributes` marks vendored or generated.'})),
          crates: Type.Optional(annotated(Count, {description: "The Rust workspace's crates."})),
        },
        {description: 'Why it was proposed: the detection pattern that matched, how many files and the first few.'},
      ),
      adopted: Nullable(Type.String(), {description: 'The authored definition that already uses it, if any.'}),
      definition: DefinitionSchema,
      needs: Type.Optional(Type.Array(CandidateNeedSchema)),
    },
    {description: 'A built-in projection that applies to the repository, as a trial definition.'},
  ),
)

/** The JSON Schema of `projections.explore`, what `projections explore --list --json` prints. */
export const CliExploreSchema = define(
  'cli/explore',
  undefined,
  Document(
    'projections.explore',
    {candidates: Type.Array(CandidateSchema)},
    {description: 'The built-in projections that apply to the repository (`projections explore --list --json`).'},
  ),
)

// Sweep ----------------------------------------------------------------------------------------------------------

/** The JSON Schema of a swept change, `cli/sweep#/$defs/change`: a revision compared with the one before it. */
export const SweepChangeSchema = define(
  'cli/sweep',
  'change',
  Closed({
    before: Type.String(),
    after: Type.String(),
    title: Type.String(),
    number: Nullable(Count, {description: 'The pull request number its message names, if any.'}),
    kind: Type.Enum(['merge', 'commit'], {description: 'A merge commit, or a first-parent commit.'}),
    date: Type.String({description: "The commit's date, ISO 8601."}),
  }),
)

/** Whether a projection could be swept: `ready`, skipped because it needs `--trust`, or failed to prepare. */
export const SweepProjectionStatusSchema = define('cli/sweep', 'projectionStatus', Type.Enum(['ready', 'trust', 'failed']))

/**
 * The JSON Schema of one swept projection, `cli/sweep#/$defs/projection`: its status and, once ready, its tally over
 * the cells. Rows are ranked best signal first. A streamed sweep prints one of these per projection.
 */
export const SweepProjectionSchema = define(
  'cli/sweep',
  'projection',
  Closed(
    {
      projection: Identifier,
      status: SweepProjectionStatusSchema,
      requiresTrust: Type.Optional(Type.Boolean()),
      error: Type.Optional(Type.String({description: 'Why it was skipped or failed.'})),
      signal: Type.Optional(
        Type.Enum(['rare', 'steady', 'unknown', 'noisy', 'quiet'], {description: 'How useful its changes look, for a ready projection.'}),
      ),
      changed: Type.Optional(annotated(Count, {description: 'Changes it showed a change on, besides version-only ones.'})),
      versionOnly: Type.Optional(annotated(Count, {description: 'Changes where only version strings moved.'})),
      failed: Type.Optional(annotated(Count, {description: 'Changes it failed on.'})),
    },
    {description: 'One projection of the sweep, and its tally over the swept changes.'},
  ),
)

/** A sweep cell's outcome. */
export const SweepCellStatusSchema = define('cli/sweep', 'cellStatus', Type.Enum(['changed', 'unchanged', 'failed']))

/** The JSON Schema of one sweep cell, `cli/sweep#/$defs/cell`: one projection on one change. */
export const SweepCellSchema = define(
  'cli/sweep',
  'cell',
  Closed(
    {
      projection: Identifier,
      before: Type.String(),
      after: Type.String(),
      status: SweepCellStatusSchema,
      changes: Type.Optional(Count),
      steps: Type.Optional(Count),
      counts: Type.Optional(Dictionary(Count, {description: 'Changes by status (`added`, `removed`, `modified`, …).'})),
      versionOnly: Type.Optional(
        Type.Literal(true, {description: 'Changed, but only version strings moved (a dependency or action bump).'}),
      ),
      error: Type.Optional(Type.String()),
      stderr: Type.Optional(Type.String({description: "The end of a failed extractor's stderr."})),
    },
    {description: 'One projection on one change: its comparison counts, or why it failed.'},
  ),
)

/** Something about the sweep as a whole, such as a shallow clone's missing history. */
export const SweepNoteSchema = define('cli/sweep', 'note', Type.String())

/** The JSON Schema of `projections.sweep`, what `projections explore --sweep --json` prints. */
export const CliSweepSchema = define(
  'cli/sweep',
  undefined,
  Document(
    'projections.sweep',
    {
      changes: Type.Array(SweepChangeSchema),
      projections: Type.Array(SweepProjectionSchema),
      cells: Type.Array(SweepCellSchema),
      notes: Type.Array(SweepNoteSchema),
    },
    {description: 'Each candidate and adopted projection tried on recent changes (`projections explore --sweep --json`).'},
  ),
)

// Adopt ----------------------------------------------------------------------------------------------------------

/** Something about how adopt chose bookmarks, or why a projection has none. */
export const AdoptNoteSchema = define('cli/adopt', 'note', Type.String())

/** The JSON Schema of `projections.adopt`, what `projections adopt --json` prints. */
export const CliAdoptSchema = define(
  'cli/adopt',
  undefined,
  Document(
    'projections.adopt',
    {
      files: Type.Array(
        Closed({
          path: Type.String(),
          before: Nullable(Type.String(), {description: 'Its current content; `null` when it is absent.'}),
          after: Type.String(),
          created: Type.Boolean(),
          changed: Type.Boolean(),
        }),
        {description: 'The definitions and the bookmarks file it writes, or would write.'},
      ),
      digest: annotated(Sha256Digest, {description: "The files' contents before, which a write must still find."}),
      written: Type.Boolean({description: '`false` for `--dry-run`.'}),
      adopted: Type.Array(Identifier),
      bookmarked: Type.Array(Closed({id: Identifier, projection: Identifier, change: SweepChangeSchema})),
      notes: Type.Array(AdoptNoteSchema),
    },
    {description: 'The definitions and bookmarks adopting projections writes (`projections adopt --json`).'},
  ),
)

// Check ----------------------------------------------------------------------------------------------------------

const CheckStatus = Type.Enum(['pass', 'fail', 'warn', 'skip'])

/** One renderer check's outcome, as the renderer checks report it. */
export const RendererCheckSchema = define(
  'cli/check',
  'rendererCheck',
  Closed({
    id: Type.String(),
    title: Type.String(),
    status: Type.Enum(['pass', 'fail', 'skip', 'advice']),
    details: Type.Array(Type.String()),
    durationMs: Type.Number({minimum: 0}),
  }),
)

/** The JSON Schema of one check step, `cli/check#/$defs/step`. */
export const CheckStepSchema = define(
  'cli/check',
  'step',
  Closed({
    id: Type.String(),
    title: Type.String(),
    status: CheckStatus,
    message: Type.String(),
    error: Type.Optional(CliErrorReportSchema),
    details: Type.Optional(Type.Array(Type.String())),
    rerun: Type.Optional(Type.String({description: 'The command that runs the failed renderer checks again.'})),
    checks: Type.Optional(Type.Array(RendererCheckSchema, {description: 'Every renderer check, on a renderer step.'})),
  }),
)

/** The JSON Schema of `projections.check`, what `projections check --json` prints. */
export const CliCheckSchema = define(
  'cli/check',
  undefined,
  Document(
    'projections.check',
    {
      ok: Type.Boolean(),
      projections: Type.Array(
        Type.Union([
          Closed({id: Identifier, title: Type.String(), ok: Type.Boolean(), steps: Type.Array(CheckStepSchema)}),
          Closed(
            {
              id: Type.String(),
              title: Type.String(),
              path: Type.String(),
              ok: Type.Literal(false),
              steps: Type.Array(CheckStepSchema),
              diagnostics: Type.Array(DefinitionDiagnosticSchema),
            },
            {description: 'A definition file that failed to load.'},
          ),
        ]),
      ),
    },
    {description: 'Projections verified end to end: extraction, comparison and renderer checks (`projections check --json`).'},
  ),
)

// Environment ----------------------------------------------------------------------------------------------------

const Strategy = Type.Enum(['fresh', 'worktree', 'clone', 'sparse', 'none'])

/** The JSON Schema of a workspace, `cli/workspaces#/$defs/workspace`. Its recorded state is `null` when unreadable. */
export const WorkspaceSchema = define(
  'cli/workspaces',
  'workspace',
  Closed({
    name: Type.String(),
    strategy: Nullable(Strategy),
    commit: Nullable(Type.String()),
    at: Nullable(Type.String()),
    scope: Type.Unknown({description: 'The scope it holds, for a sparse workspace; `null` otherwise.'}),
    path: Type.String(),
    busy: Type.Boolean({description: 'Whether a run is using it.'}),
    prepared: Type.Array(Closed({id: Type.String(), status: Nullable(Type.String()), at: Nullable(Type.String())})),
  }),
)

/** The JSON Schema of `projections.workspaces`, what `projections workspace list --json` prints. */
export const CliWorkspacesSchema = define(
  'cli/workspaces',
  undefined,
  Document(
    'projections.workspaces',
    {directory: Type.String(), workspaces: Type.Array(WorkspaceSchema)},
    {description: 'The workspaces Projections keeps for the repository (`projections workspace list --json`).'},
  ),
)

/** The JSON Schema of `projections.workspace-clean`, what `projections workspace clean --json` prints. */
export const CliWorkspaceCleanSchema = define(
  'cli/workspace-clean',
  undefined,
  Document(
    'projections.workspace-clean',
    {removed: Type.Array(Type.String(), {description: 'The workspaces removed; busy ones are kept.'})},
    {description: 'The workspaces `projections workspace clean --json` removed.'},
  ),
)

/** A prepare step's last run in the working tree. */
const LastRun = Closed({
  key: Type.String(),
  at: Type.String(),
  durationMs: Count,
  log: Type.String(),
  status: Type.Enum(['succeeded', 'failed']),
  error: Type.Optional(Type.String()),
})

/** The JSON Schema of the environment report, `cli/doctor#/$defs/environment`. */
export const EnvironmentReportSchema = define(
  'cli/doctor',
  'environment',
  Closed({
    workspace: Type.Union([
      Closed({strategy: Strategy, source: Type.Enum(['flag', 'config', 'environment', 'automatic']), reason: Type.String()}),
      Closed({error: Type.String()}),
    ]),
    workspaces: Type.Optional(Type.Array(WorkspaceSchema)),
    workspacesError: Type.Optional(Type.String()),
    declared: Type.Optional(Nullable(Type.String(), {description: 'The environment file, or `null` when none is declared.'})),
    error: Type.Optional(Type.String()),
    prepare: Type.Optional(
      Type.Array(
        Closed({
          id: Type.String(),
          run: Type.Array(Type.String()),
          directory: Type.String(),
          key: Type.String(),
          state: Type.Enum(['current', 'stale', 'failed', 'never']),
          last: Type.Optional(LastRun),
        }),
      ),
    ),
    toolchain: Type.Optional(Type.Array(Type.Array(Type.String()))),
    devcontainer: Type.Optional(Nullable(Type.String())),
    missing: Type.Optional(Type.Array(Type.String())),
  }),
)

/** A doctor finding. */
export const DoctorItemSchema = define(
  'cli/doctor',
  'item',
  Closed({status: Type.Enum(['pass', 'warn', 'fail']), title: Type.String(), message: Type.String()}),
)

/** The JSON Schema of `projections.doctor`, what `projections doctor --json` prints. */
export const CliDoctorSchema = define(
  'cli/doctor',
  undefined,
  Document(
    'projections.doctor',
    {
      ok: Type.Boolean(),
      items: Type.Array(DoctorItemSchema),
      projections: Type.Array(Closed({id: Identifier, title: Type.String(), ok: Type.Boolean(), items: Type.Array(DoctorItemSchema)})),
      environment: Type.Optional(EnvironmentReportSchema),
    },
    {description: 'What the checkout needs to run its projections, found without running anything (`projections doctor --json`).'},
  ),
)

/** The JSON Schema of `projections.prepare`, what `projections prepare --json` prints. */
export const CliPrepareSchema = define(
  'cli/prepare',
  undefined,
  Document(
    'projections.prepare',
    {
      target: Type.String({description: '`working-tree`, or the commit whose workspace was prepared.'}),
      environment: Type.String({description: 'The environment file.'}),
      root: Type.String({description: 'Where the steps ran.'}),
      strategy: Type.Optional(Type.Enum(['worktree', 'clone', 'sparse'], {description: "The workspace's strategy, for a commit."})),
      notes: Type.Optional(Type.Array(Type.String())),
      steps: Type.Array(
        Type.Union([
          Closed({id: Type.String(), key: Type.String(), status: Type.Literal('current')}, {description: 'Unchanged keys: not run.'}),
          Closed({id: Type.String(), key: Type.String(), status: Type.Literal('succeeded'), durationMs: Count, log: Type.String()}),
        ]),
      ),
    },
    {description: "The environment's prepare steps, run in the working tree or a commit's workspace (`projections prepare --json`)."},
  ),
)

// Batches --------------------------------------------------------------------------------------------------------

/** The JSON Schema of one batch result, `cli/batch#/$defs/result`. */
export const BatchResultSchema = define(
  'cli/batch',
  'result',
  Closed(
    {
      id: Identifier,
      status: Type.Enum(['extracted', 'changed', 'unchanged', 'head-only', 'base-only', 'error'], {
        description:
          '`extracted` (show), `changed` or `unchanged` (compared), `head-only` or `base-only` (one revision defines it, shown alone), or `error`.',
      }),
      projectionId: Type.Optional(
        annotated(Identifier, {description: "A bookmark's projection, for `bookmark run`, whose `id` is the bookmark's."}),
      ),
      extraction: Type.Optional(ExtractionDocumentSchema),
      comparison: Type.Optional(ComparisonDocumentSchema),
      notices: Type.Optional(Type.Array(Type.String())),
      review: Type.Optional(
        Closed(
          {reviewable: Count, content: Count, identity: Count, variation: Count},
          {description: "The engine's review counts of a comparison."},
        ),
      ),
      diagnostics: Type.Optional(Type.Array(CliDiagnosticSchema, {description: 'Why it failed, for `error`.'})),
      definition: Type.Optional(annotated(DefinitionSchema, {description: 'Its definition, for `error` once it resolved.'})),
    },
    {description: "One projection's (or bookmark's) result: its document, or why it failed."},
  ),
)

/** The JSON Schema of `projections.batch`, what `show --all`, `compare --all` and `bookmark run` print with `--json` or write with `--output`. */
export const CliBatchSchema = define(
  'cli/batch',
  undefined,
  Document(
    'projections.batch',
    {
      operation: Type.Enum(['show', 'compare', 'bookmarks']),
      results: Type.Array(BatchResultSchema, {description: 'Ordered by ID.'}),
      failed: annotated(Count, {description: 'Results whose status is `error`.'}),
    },
    {description: 'Every projection (or bookmark) at once: `show --all`, `compare --all` and `bookmark run` with `--json` or `--output`.'},
  ),
)

/** The JSON Schema of `projections.pull-request`, what `projections pr --json` prints. */
export const CliPullRequestSchema = define(
  'cli/pull-request',
  undefined,
  Document(
    'projections.pull-request',
    {
      repository: Type.String({description: '`owner/name`.'}),
      number: Count,
      url: Type.String(),
      base: Type.String(),
      head: Type.String(),
      mergeBase: Type.String(),
      fork: Type.Boolean(),
      execution: Type.Literal('untrusted'),
      definition: Type.Literal('base'),
      changedProjections: Type.Array(Closed({id: Identifier, notices: Type.Array(Type.String())})),
      comparisons: CliBatchSchema,
    },
    {description: "A pull request reviewed without running its code, with the base's definitions (`projections pr --json`)."},
  ),
)

// Extractors -----------------------------------------------------------------------------------------------------

const ExtractorProperties = {
  id: Identifier,
  title: Type.String(),
  description: Type.String(),
  schema: Type.String({description: 'The domain schema its extractions use, such as `graph/v0`.'}),
  renderer: Type.String({description: 'The built-in renderer its definition template uses.'}),
  trust: Type.Enum(['none', 'when-executing-tools'], {description: 'Whether it runs repository code (anything but `none`).'}),
  access: Type.Enum(['files', 'checkout'], {description: 'File reads only, or a checkout.'}),
  determinism: Type.Enum(['pure', 'environmental', 'observed']),
  inputs: Dictionary(Type.String(), {description: 'Its inputs, each with what it means.'}),
  template: annotated(DefinitionSchema, {description: 'The definition `projections init --extractor` writes.'}),
  detects: Type.Array(Type.String(), {description: 'The file patterns that mean it may apply.'}),
}

/** The JSON Schema of a built-in extractor, `cli/extractors#/$defs/extractor`. */
export const ExtractorDescriptorSchema = define('cli/extractors', 'extractor', Closed(ExtractorProperties))

/** The JSON Schema of `projections.extractors`, what `projections extractor list --json` prints. */
export const CliExtractorsSchema = define(
  'cli/extractors',
  undefined,
  Document(
    'projections.extractors',
    {extractors: Type.Array(ExtractorDescriptorSchema)},
    {description: 'The built-in extractors (`projections extractor list --json`).'},
  ),
)

/** The JSON Schema of `projections.extractor`, what `projections extractor view <id> --json` prints. */
export const CliExtractorSchema = define(
  'cli/extractor',
  undefined,
  Document('projections.extractor', ExtractorProperties, {
    description: 'One built-in extractor: its inputs, schema, renderer and definition template (`projections extractor view --json`).',
  }),
)

// Validate -------------------------------------------------------------------------------------------------------

/** The JSON Schema of what `projections validate --json` prints. Its `format` is the validated document's, so it has no kind of its own. */
export const CliValidationSchema = define(
  'cli/validation',
  undefined,
  Closed(
    {
      valid: Type.Literal(true),
      format: Type.Enum(['projections.extraction', 'projections.comparison', 'projections.scenarios', 'extraction'], {
        description: 'What was validated: a saved extraction, a saved comparison, scenarios, or a bare extraction.',
      }),
      scenarios: Type.Optional(annotated(Count, {description: 'The scenarios, for `projections.scenarios`.'})),
      reproduced: Type.Optional(
        Type.Literal(false, {description: "A comparison by a custom comparator, which wasn't recomputed without `--comparator`."}),
      ),
    },
    {description: 'A valid saved extraction, comparison or scenarios document (`projections validate --json`).'},
  ),
)

// Viewer ---------------------------------------------------------------------------------------------------------

const Side = Closed({ref: Type.String(), commit: Nullable(Type.String())})

/** The JSON Schema of `projections.view`, what `projections view show`, `view current` and `view refresh` print with `--json`. */
export const CliViewSchema = define(
  'cli/view',
  undefined,
  Type.Union(
    [
      Document(
        'projections.view',
        {
          shown: Type.Literal(false),
          viewer: Passed('The viewer.'),
          url: Passed("The viewer's page."),
          viewers: Passed('The other viewers running.'),
        },
        {description: 'Nothing is shown yet.'},
      ),
      Document(
        'projections.view',
        {
          shown: Type.Literal(true),
          surface: Type.Literal('viewer'),
          viewer: Passed('The viewer.'),
          url: Passed("The viewer's page."),
          chosenBy: Passed('Who chose the projection: the agent, or the person from the page.'),
          viewers: Passed('The other viewers running.'),
          pages: Count,
          seen: Passed('What the open pages saw.'),
          projection: Type.String(),
          title: Type.String(),
          choice: Passed('How the revisions were chosen.'),
          compared: Type.String(),
          before: Nullable(Side),
          after: Side,
          scenario: Passed('The scenario shown, for fixtures.'),
          mode: Passed('The comparison mode.'),
          selection: Passed('What the person selected, from the current page.'),
          page: Passed("The current page's view."),
          failures: Passed("The current page's failures."),
          document: Nullable(
            Closed({
              path: Type.String(),
              format: Passed("The document's format."),
              renderer: Type.Union([Closed({builtIn: Passed('The built-in renderer.')}), Closed({bundle: Type.String()})]),
            }),
            {description: 'The saved document shown, instead of the repository.'},
          ),
          rendererBuild: Nullable(
            Closed({
              phase: Type.String(),
              error: Passed('Why the build failed.'),
              script: Passed('The build script.'),
              package: Passed("The renderer's package."),
              bundled: Type.Boolean(),
            }),
          ),
        },
        {description: 'What the viewer shows.'},
      ),
      Closed({error: Type.String()}, {description: 'The viewer refused; the command fails. It has no `format`.'}),
    ],
    {description: 'What the viewer shows and what the person selected (`projections view show|current|refresh --json`).'},
  ),
)

/** The JSON Schema of `projections.screenshot`, what `projections view screenshot --json` prints. */
export const CliScreenshotSchema = define(
  'cli/screenshot',
  undefined,
  Type.Union(
    [
      Document(
        'projections.screenshot',
        {
          projection: Passed('The projection drawn.'),
          scenario: Passed('The scenario drawn, or `null`.'),
          before: Passed('The revision before, or `null`.'),
          after: Passed('The revision after, or `null` for a scenario.'),
          mode: Nullable(Type.String()),
          progress: Passed('The comparison progress drawn.'),
          theme: Type.String(),
          width: Count,
          height: Count,
          notices: Type.Array(Type.String()),
          bytes: Count,
        },
        {description: 'A projection rendered by its renderer.'},
      ),
      Document(
        'projections.screenshot',
        {
          page: Type.Literal(true),
          viewer: Type.String(),
          projection: Type.String(),
          theme: Type.String(),
          width: Count,
          height: Count,
          notices: Type.Array(Type.String()),
          bytes: Count,
        },
        {description: "The viewer's page, captured with `--page`."},
      ),
      Closed({error: Type.String()}, {description: 'The viewer refused; the command fails. It has no `format`.'}),
    ],
    {description: 'The PNG `projections view screenshot --json` wrote, and what it shows.'},
  ),
)

/** Every CLI document, by schema name; `packages/cli/test/json-output.test.mjs` validates the CLI's output against them. */
export const cliSchemaDocuments = [
  {name: 'cli/adopt', title: 'CLI adopt', schema: CliAdoptSchema},
  {name: 'cli/batch', title: 'CLI batch', schema: CliBatchSchema},
  {name: 'cli/check', title: 'CLI check', schema: CliCheckSchema},
  {name: 'cli/doctor', title: 'CLI doctor', schema: CliDoctorSchema},
  {name: 'cli/error', title: 'CLI error', schema: CliErrorSchema},
  {name: 'cli/explore', title: 'CLI explore candidates', schema: CliExploreSchema},
  {name: 'cli/extractor', title: 'CLI extractor', schema: CliExtractorSchema},
  {name: 'cli/extractors', title: 'CLI extractor list', schema: CliExtractorsSchema},
  {name: 'cli/list', title: 'CLI list', schema: CliListSchema},
  {name: 'cli/prepare', title: 'CLI prepare', schema: CliPrepareSchema},
  {name: 'cli/pull-request', title: 'CLI pull request review', schema: CliPullRequestSchema},
  {name: 'cli/screenshot', title: 'CLI viewer screenshot', schema: CliScreenshotSchema},
  {name: 'cli/sweep', title: 'CLI sweep', schema: CliSweepSchema},
  {name: 'cli/validation', title: 'CLI validation', schema: CliValidationSchema},
  {name: 'cli/view', title: 'CLI viewer', schema: CliViewSchema},
  {name: 'cli/workspace-clean', title: 'CLI workspace clean', schema: CliWorkspaceCleanSchema},
  {name: 'cli/workspaces', title: 'CLI workspace list', schema: CliWorkspacesSchema},
]

/** A `projections.error` document: what a command run with `--json` or `--output` prints when it fails. */
export type CliError = Static<typeof CliErrorSchema>
/** A failure report: a stable code, the message, diagnostics, and optionally a hint and an extractor's stderr. */
export type CliErrorReport = Static<typeof CliErrorReportSchema>
/** One problem the engine or runner found, in a failure report or a batch result. */
export type CliDiagnostic = Static<typeof CliDiagnosticSchema>
/** The `projections.list` document `projections list --json` prints. */
export type CliList = Static<typeof CliListSchema>
/** A definition file that doesn't load, as `projections list --json` lists it. */
export type InvalidDefinition = Static<typeof InvalidDefinitionSchema>
/** A built-in projection `projections explore` proposes, as a trial definition. */
export type Candidate = Static<typeof CandidateSchema>
/** The `projections.explore` document `projections explore --list --json` prints. */
export type CliExplore = Static<typeof CliExploreSchema>
/** A change a sweep tries: a revision compared with the one before it. */
export type SweepChange = Static<typeof SweepChangeSchema>
/** One swept projection: its status and, once ready, its tally over the swept changes. */
export type SweepProjection = Static<typeof SweepProjectionSchema>
/** One projection on one swept change: its comparison counts, or why it failed. */
export type SweepCell = Static<typeof SweepCellSchema>
/** The `projections.sweep` document `projections explore --sweep --json` prints. */
export type CliSweep = Static<typeof CliSweepSchema>
/** The `projections.adopt` document `projections adopt --json` prints. */
export type CliAdopt = Static<typeof CliAdoptSchema>
/** One step of a projection's check: its status and message, and any error, details or renderer checks. */
export type CheckStep = Static<typeof CheckStepSchema>
/** The `projections.check` document `projections check --json` prints. */
export type CliCheck = Static<typeof CliCheckSchema>
/** A workspace Projections keeps for the repository, as `projections workspace list --json` lists it. */
export type Workspace = Static<typeof WorkspaceSchema>
/** The `projections.workspaces` document `projections workspace list --json` prints. */
export type CliWorkspaces = Static<typeof CliWorkspacesSchema>
/** The `projections.workspace-clean` document `projections workspace clean --json` prints. */
export type CliWorkspaceClean = Static<typeof CliWorkspaceCleanSchema>
/** The environment a `projections.doctor` document reports: declared, prepared and missing, and the workspace strategy. */
export type EnvironmentReport = Static<typeof EnvironmentReportSchema>
/** The `projections.doctor` document `projections doctor --json` prints. */
export type CliDoctor = Static<typeof CliDoctorSchema>
/** The `projections.prepare` document `projections prepare --json` prints. */
export type CliPrepare = Static<typeof CliPrepareSchema>
/** One projection's (or bookmark's) result in a `projections.batch` document. */
export type BatchResult = Static<typeof BatchResultSchema>
/** The `projections.batch` document `show --all`, `compare --all` and `bookmark run` print with `--json` or write with `--output`. */
export type CliBatch = Static<typeof CliBatchSchema>
/** The `projections.pull-request` document `projections pr --json` prints. */
export type CliPullRequest = Static<typeof CliPullRequestSchema>
/** A built-in extractor, as `projections extractor list --json` lists it. */
export type ExtractorDescriptor = Static<typeof ExtractorDescriptorSchema>
/** The `projections.extractors` document `projections extractor list --json` prints. */
export type CliExtractors = Static<typeof CliExtractorsSchema>
/** The `projections.extractor` document `projections extractor view --json` prints. */
export type CliExtractor = Static<typeof CliExtractorSchema>
/** What `projections validate --json` prints for a valid document. */
export type CliValidation = Static<typeof CliValidationSchema>
/** The `projections.view` document `projections view show`, `current` and `refresh` print with `--json`, or the viewer's refusal. */
export type CliView = Static<typeof CliViewSchema>
/** The `projections.screenshot` document `projections view screenshot --json` prints, or the viewer's refusal. */
export type CliScreenshot = Static<typeof CliScreenshotSchema>
