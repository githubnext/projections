// The documents `check`, `doctor`, `prepare` and `workspace` print.
import Type from 'typebox'
import {CliErrorReportSchema, Count, DefinitionDiagnosticSchema, Document, Nullable, Passed} from './cli-common.js'
import {Identifier} from './definition.js'
import {annotated, Closed, define, Dictionary} from './support.js'
import {VerificationSchema} from './verification.js'
import {fullPercent} from '../constants.js'

// Check ----------------------------------------------------------------------------------------------------------

const CheckStatus = Type.Enum(['pass', 'fail', 'warn', 'skip'])

/** One renderer check's outcome, as the renderer checks report it. */
export const RendererCheckSchema = define(
  'cli/check',
  'rendererCheck',
  Closed({
    id: Type.String(),
    title: Type.String(),
    status: Type.Enum(['pass', 'fail', 'skip', 'advice', 'inconclusive'], {
      description:
        '`inconclusive` when the renderer document didn’t answer a measurement in time (a busy machine, say): it says nothing about the renderer.',
    }),
    details: Type.Array(Type.String()),
    durationMs: Type.Number({minimum: 0}),
  }),
)

/** Where in a comparator test file: its path, line and column. */
const TestLocation = Closed({path: Type.String(), line: Count, column: Count})

/** A comparator test file's problem: the JSON pointer of what is wrong, and why. */
export const ComparatorTestDiagnosticSchema = define(
  'cli/check',
  'comparatorTestDiagnostic',
  Closed({pointer: Type.String(), message: Type.String(), location: TestLocation}),
)

/** The JSON Schema of one comparator test case's outcome, `cli/check#/$defs/comparatorTestCase`. */
export const ComparatorTestCaseSchema = define(
  'cli/check',
  'comparatorTestCase',
  Closed({
    id: Type.String(),
    name: Type.String(),
    status: Type.Enum(['pass', 'fail', 'skip']),
    location: TestLocation,
    failures: Type.Array(
      Closed({
        expectation: Type.String({description: 'The JSON pointer of the expectation that failed.'}),
        message: Type.String(),
        location: TestLocation,
        expected: Type.Optional(Passed('What the case expected.')),
        actual: Type.Optional(Passed('What the comparator produced.')),
        diff: Type.Optional(Type.String()),
      }),
    ),
    message: Type.Optional(Type.String({description: 'Why it failed or was skipped.'})),
    durationMs: Count,
  }),
)

/** One rules entry a coverage report lists, uncovered or excluded. */
const CoverageEntry = Closed({
  category: Type.String(),
  path: Type.String(),
  line: Count,
  column: Count,
  message: Type.String(),
  excluded: Type.Optional(Type.String({description: 'Why it is excluded from coverage (its `coverage-ignore:` reason).'})),
})

/** The JSON Schema of a comparator test file's rule coverage, `cli/check#/$defs/comparatorCoverage` (`check --coverage`). */
export const ComparatorCoverageSchema = define(
  'cli/check',
  'comparatorCoverage',
  Closed({
    comparator: Type.String({description: 'The comparator file.'}),
    summary: Type.Union(
      [
        Dictionary(Closed({covered: Count, total: Count, excluded: Count, percent: Type.Number({minimum: 0, maximum: fullPercent})})),
        Type.Null(),
      ],
      {description: 'Covered of total, by category (functions, expressions, branches); `null` when nothing ran.'},
    ),
    uncovered: Type.Optional(Type.Array(CoverageEntry)),
    excluded: Type.Optional(Type.Array(CoverageEntry)),
    entries: Type.Optional(Passed("The rules interpreter's raw coverage.")),
  }),
)

/**
 * A structural verification's finding as an editor's problem (`cli/check#/$defs/rulesProblem`): the SARIF log's result
 * for it, at the code the violation's evidence cites or else at its rule in the rules file.
 */
export const RulesProblemSchema = define(
  'cli/check',
  'rulesProblem',
  Closed({
    rule: Type.String({
      description: "`<projection>/<rule>`, or a rules file's own problem: `stale-exception`, `loose-exception` or `unenforceable-rules`.",
    }),
    level: Type.Enum(['error', 'warning', 'note'], {
      description:
        "SARIF's level: `error` for a required rule's violation and anything else that fails, `warning` for an advisory rule's, `note` for an inconclusive rule.",
    }),
    message: Type.String(),
    location: Closed({path: Type.String(), line: Type.Optional(Count), column: Type.Optional(Count)}),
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
    file: Type.Optional(Type.String({description: 'The comparator test file, on a comparator tests step, whether or not it exists.'})),
    cases: Type.Optional(Type.Array(ComparatorTestCaseSchema)),
    diagnostics: Type.Optional(Type.Array(ComparatorTestDiagnosticSchema, {description: 'Why the comparator test file is invalid.'})),
    written: Type.Optional(Type.Array(Type.String(), {description: 'The snapshots `--update` wrote.'})),
    coverage: Type.Optional(ComparatorCoverageSchema),
    verification: Type.Optional(
      annotated(VerificationSchema, {
        description: "On a structural rules step: what enforcing the rules found in the working tree's extraction.",
      }),
    ),
    problems: Type.Optional(
      Type.Array(RulesProblemSchema, {
        description:
          "On a structural rules or rule tests step: what it found, each at its place, for an editor's problems; excepted violations aren't problems.",
      }),
    ),
    languages: Type.Optional(
      Type.Array(
        Closed({
          locale: Type.String({description: "The catalog's locale, as its file is named."}),
          translated: Type.Integer({minimum: 0, description: "How many of the definition's texts the catalog words."}),
          total: Type.Integer({minimum: 0, description: 'How many texts the definition has that a catalog may word.'}),
          untranslated: Type.Array(Type.String(), {
            description: "The texts the catalog leaves to the definition's English, by JSON Pointer; a view says them in English.",
          }),
        }),
        {description: "On the languages step: how much of the definition's own text each of its catalogs words, by locale."},
      ),
    ),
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
          define(
            'cli/check',
            'projection',
            Closed(
              {id: Identifier, title: Type.String(), ok: Type.Boolean(), steps: Type.Array(CheckStepSchema)},
              {description: 'A projection checked: each step of its check.'},
            ),
          ),
          define(
            'cli/check',
            'invalidProjection',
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
    {
      removed: Type.Array(Type.String(), {description: 'The workspaces removed; busy ones are kept.'}),
      kept: Type.Optional(
        Type.Array(
          Closed({
            name: Type.String(),
            reason: Type.String({
              description: 'Why it was kept: a run is using it, or a killed run may have left its extractor running there.',
            }),
          }),
          {description: 'The workspaces kept, each with why.'},
        ),
      ),
    },
    {description: 'The workspaces `projections workspace clean --json` removed, and those it kept.'},
  ),
)

/** The JSON Schema of `projections.cache-prune`, what `projections cache prune --json` prints. */
export const CliCachePruneSchema = define(
  'cli/cache-prune',
  undefined,
  Document(
    'projections.cache-prune',
    {
      caches: Type.Array(
        Closed({
          id: Type.String({
            description:
              "The cache: `go` for the Go build cache, `goModules` for the Go module cache, `cargoTarget` for the Cargo target directories and `extractor` for the custom extractors' caches.",
          }),
          title: Type.String(),
          path: Type.String(),
          budget: Count,
          before: Type.Integer({minimum: 0, maximum: Number.MAX_SAFE_INTEGER, description: 'Its size in bytes before trimming.'}),
          after: Type.Integer({minimum: 0, maximum: Number.MAX_SAFE_INTEGER, description: 'Its size in bytes after trimming.'}),
          removed: Count,
          busy: Type.Boolean({description: 'Whether another Projections process was extracting with it, so it was left alone.'}),
        }),
        {
          description:
            'Each cache Projections keeps for extractors, trimmed least recently used entries first to three quarters of its budget when over it.',
        },
      ),
      swiftBuilds: Type.Optional(
        Closed(
          {
            path: Type.String(),
            before: Type.Integer({minimum: 0, maximum: Number.MAX_SAFE_INTEGER, description: 'Their size in bytes before pruning.'}),
            after: Type.Integer({minimum: 0, maximum: Number.MAX_SAFE_INTEGER, description: 'Their size in bytes after pruning.'}),
            removed: Count,
            busy: Type.Boolean({
              description: 'Whether another Projections process was building or running a Swift built-in, so they were left alone.',
            }),
          },
          {
            description:
              "The Swift built-ins' build directories (`swift-builds` in the per-user cache), present when they exist: the builds of an older Projections version, or of another build of this version, are removed.",
          },
        ),
      ),
    },
    {description: 'The toolchain caches `projections cache prune --json` trimmed to their budgets.'},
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
  after: Type.Optional(
    Type.String({
      description: 'The earlier step that has run since, which may have undone what this run did: until this step runs again, it is due.',
    }),
  ),
})

/** The JSON Schema of the environment report, `cli/doctor#/$defs/environment`. */
export const EnvironmentReportSchema = define(
  'cli/doctor',
  'environment',
  Closed({
    workspace: Type.Union([
      define(
        'cli/doctor',
        'workspaceStrategy',
        Closed(
          {strategy: Strategy, source: Type.Enum(['flag', 'config', 'environment', 'automatic']), reason: Type.String()},
          {description: 'The workspace strategy in effect, where it was set, and why.'},
        ),
      ),
      define(
        'cli/doctor',
        'workspaceError',
        Closed({error: Type.String()}, {description: "Why the workspace strategy couldn't be chosen."}),
      ),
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
          after: Type.Optional(
            Type.String({
              description:
                'Why a step whose own key files are unchanged is stale: this earlier step has run since its last run, or is due, and what it writes may undo what this one did.',
            }),
          ),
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
          define(
            'cli/prepare',
            'currentStep',
            Closed({id: Type.String(), key: Type.String(), status: Type.Literal('current')}, {description: 'Unchanged keys: not run.'}),
          ),
          define(
            'cli/prepare',
            'ranStep',
            Closed(
              {id: Type.String(), key: Type.String(), status: Type.Literal('succeeded'), durationMs: Count, log: Type.String()},
              {description: 'A step that ran and succeeded; a failed step fails the command.'},
            ),
          ),
        ]),
      ),
    },
    {description: "The environment's prepare steps, run in the working tree or a commit's workspace (`projections prepare --json`)."},
  ),
)

// Version, init and notes --------------------------------------------------------------------------------------------

/** The JSON Schema of `projections.version`, what `projections --version --json` prints. */
export const CliVersionSchema = define(
  'cli/version',
  undefined,
  Document(
    'projections.version',
    {
      cli: Type.String({description: "The CLI's version: the release, or `<next>-dev.<commit>` for a development build."}),
      capabilities: Type.Array(Type.String(), {
        description:
          'What this CLI can do, each a stable name a script checks for before relying on it (decision 0234): `apng`, `apng-color-modes`, `color-mode`, `color-modes`, `image-themes`, `init-json`, `locale`, `max-width`, `not-comparable`, `notes-file`, `pr-artifact-art` and `renderer-bundle`. A later CLI may list more. A CLI from before this document lists none: compare its version instead.',
      }),
      helpers: Type.Array(Type.String(), {
        description:
          'The sets of extractor helpers this build embeds, by their directory under `helpers` (`dotnet-programs`, `java-sdk`, `node` …): none for a source build, and a build without a toolchain leaves its set out.',
      }),
    },
    {
      description:
        'What the CLI can do (`projections --version --json`), so a script asks it rather than reading the words an option is refused in.',
    },
  ),
)

/** The JSON Schema of `projections.init`, what `projections init --json` prints. */
export const CliInitSchema = define(
  'cli/init',
  undefined,
  Document(
    'projections.init',
    {
      created: Type.Array(Type.String(), {description: 'The files it created, relative to the repository.'}),
      updated: Type.Array(Type.String(), {description: 'The files it changed.'}),
      kept: Type.Array(Type.String(), {description: 'The files it left as they were.'}),
      renderer: Type.Optional(Type.String({description: 'The custom renderer package directory, when it created one.'})),
      skill: Type.Optional(
        Closed(
          {
            directory: Type.String({description: 'The skills directory it chose, relative to the repository.'}),
            placements: Type.Array(
              Closed({
                path: Type.String({description: 'Where the skill is, relative to the repository.'}),
                action: Type.Enum(['created', 'updated', 'unchanged', 'kept', 'linked', 'removed'], {
                  description: 'What it did there: `removed` is a copy it wrote before, removed so agents see one skill.',
                }),
                reason: Type.Optional(Type.String({description: 'Why it kept the file as it was, with `kept`.'})),
                target: Type.Optional(Type.String({description: 'What the link points to, with `linked`.'})),
                agents: Type.Array(Type.String(), {description: 'The agents that read it there.'}),
              }),
            ),
            notes: Type.Array(Type.String(), {description: 'What it says about where the skill went.'}),
          },
          {description: 'Where it wrote, linked, kept or removed the agent skill. Absent with `--no-skill`.'},
        ),
      ),
      prompt: Type.String({description: 'What to ask a coding agent to build the projection (or the parts it added) with.'}),
      text: Type.String({description: 'What it prints without `--json`, for a person: what it wrote, the next steps and the prompt.'}),
    },
    {
      description:
        'What `projections init --json` wrote, and the prompt for a coding agent. A refusal is a `projections.error` with the code `PROJECTION_EXISTS` or `LANGUAGE_REQUIRED`.',
    },
  ),
)

/** The JSON Schema of `projections.notes`, what `--notes FILE` writes. */
export const CliNotesSchema = define(
  'cli/notes',
  undefined,
  Document(
    'projections.notes',
    {
      notes: Type.Array(
        Closed({
          severity: Type.Enum(['note', 'warning']),
          message: Type.String(),
        }),
        {description: 'In the order the CLI said them on stderr.'},
      ),
    },
    {description: 'The notes and warnings drawing gave (`show` or `compare` with `--notes FILE`), which it also says on stderr.'},
  ),
)
