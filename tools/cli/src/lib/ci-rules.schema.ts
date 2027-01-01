// The schema of .github/ci-rules.json, the rules that decide what CI runs for a change (CONTRIBUTING.md#what-ci-runs).
// The planner (ci-plan.ts) reads the file without this module, so CI's `changes` job needs no install; the tools
// package's tests validate the file against it, and tools/scripts/ci-schemas.mjs generates .github/ci-rules.schema.json
// from it for editors.
import Type, {type Static} from 'typebox'

const Description = Type.String({
  minLength: 1,
  description: 'What the rule does and why. The run summary prints it as the reason a job runs.',
})
const Globs = Type.Array(Type.String({minLength: 1}), {
  description: 'Repository paths: `*` within a path segment, `**` across segments.',
})
const Name = Type.String({pattern: '^[a-z][a-z0-9-]*$'})
const Facts = {
  mutants: 'The files the cargo-mutants configurations (.cargo/mutants*.toml) examine (examine_globs, without exclude_globs)',
  coverage: 'The crates whose coverage gates (.cargo/coverage.json) run when a change reaches them',
  coverageWatch: 'The files whose change runs a coverage gate (`watch` in .cargo/coverage.json)',
  harnessRenderers: 'The renderers the renderer harness tests: packages/renderers/<name> with a scenarios.json',
}

/** A set of workspaces and crates, by directory. */
const Selector = Type.Union(
  [
    Type.String({minLength: 1, description: 'A glob of workspace and crate directories, or `@name`: another group'}),
    Type.Object({kind: Type.Union([Type.Literal('crate'), Type.Literal('npm'), Type.Literal('dotnet')])}, {additionalProperties: false}),
    Type.Object({facts: Type.Union([Type.Literal('coverage'), Type.Literal('harnessRenderers')])}, {additionalProperties: false}),
  ],
  {description: `A glob, \`@group\`, {"kind": "crate" | "npm" | "dotnet"}, or {"facts": …}: ${Facts.coverage}; ${Facts.harnessRenderers}`},
)

const Strict = {additionalProperties: false}

/**
 * When a job, matrix entry, browser suite or condition runs, for a pull request that follows its change. A full run
 * runs everything, whatever `when` says.
 */
export const When = Type.Cyclic(
  {
    When: Type.Union([
      Type.Literal('always', {description: 'Every pull request, whatever changed: for jobs that check the whole repository cheaply'}),
      Type.Literal('never', {description: 'Only in full runs'}),
      Type.Literal('docsOnly', {description: 'Every changed file is documentation'}),
      Type.Literal('osGuarded', {
        description:
          "A changed code file's edited lines fall inside code guarded for one OS: a `#![cfg(…)]` or `//go:build` file, or a Rust item under an OS `#[cfg(…)]` (the whole file is read to find the guard)",
      }),
      Type.Object({if: Name}, {...Strict, description: 'A named condition holds'}),
      Type.Object(
        {changes: Type.Union([Globs, Type.Object({facts: Type.Union([Type.Literal('mutants'), Type.Literal('coverage')])}, Strict)])},
        {
          ...Strict,
          description: `A changed file's path matches, whatever its class; {"facts": "mutants"}: ${Facts.mutants}; {"facts": "coverage"}: ${Facts.coverageWatch}`,
        },
      ),
      Type.Object(
        {touches: Name},
        {
          ...Strict,
          description: 'A workspace or crate in the group is touched: it contains, builds in or reads (tests included) a changed file',
        },
      ),
      Type.Object(
        {reaches: Name},
        {
          ...Strict,
          description:
            'A workspace or crate in the group is reached: touched, or depending on one that contains or builds in a changed file (a crate whose tests alone read a file is touched, but its dependants are not reached through it)',
        },
      ),
      Type.Object(
        {contains: Type.Array(Type.String({minLength: 1}), {minItems: 1})},
        {
          ...Strict,
          description:
            "A changed code file's changed lines, three lines of context around each, before or after the change (a new or deleted file whole), match one of these regular expressions",
        },
      ),
      Type.Object({any: Type.Array(Type.Ref('When'), {minItems: 1})}, {...Strict, description: 'Any of these holds'}),
      Type.Object({not: Type.Ref('When')}, {...Strict, description: 'This does not hold'}),
    ]),
  },
  'When',
)

const FileRule = Type.Object(
  {
    description: Description,
    paths: Globs,
    except: Type.Optional(Globs),
    class: Type.Union(
      [Type.Literal('lockfile'), Type.Literal('full'), Type.Literal('docs'), Type.Literal('checks'), Type.Literal('code')],
      {
        description: [
          'lockfile (package-lock.json, Cargo.lock): code for the workspaces and crates whose resolved dependencies changed; full when the root package’s own dependencies changed, or there is no earlier version to compare.',
          'full: run everything.',
          'docs: documentation; checks instead when a crate or generator reads it.',
          "checks: the Linux checks alone, which run every crate's tests and generator's check.",
          'code: touches the workspace or crate containing the file and those reading it by path; with none, the Linux checks alone.',
        ].join(' '),
      },
    ),
  },
  Strict,
)

const Shards = Type.Union([Type.Integer({minimum: 1}), Type.Record(Type.String({minLength: 1}), Type.Integer({minimum: 1}))], {
  description: 'Jobs to shard the suite across: a number, or a number per Playwright project',
})

const Suite = Type.Object(
  {
    description: Description,
    when: Type.Optional(When),
    shards: Type.Optional(Shards),
    chromiumShards: Type.Optional(
      Type.Integer({
        minimum: 1,
        description:
          'Shards when the suite runs in Chromium alone (a plan without `platforms`), instead of `shards`: each shard builds for about 14 minutes, so fewer projects need fewer',
      }),
    ),
    macos: Type.Optional(
      Type.Record(Type.String({minLength: 1}), Type.Integer({minimum: 1}), {description: 'Shards per project on macOS'}),
    ),
    narrow: Type.Optional(
      Type.Object(
        {
          description: Description,
          group: Name,
          projects: Type.Optional(
            Type.Record(Type.String({minLength: 1}), Type.Array(Name, {minItems: 1}), {
              description: 'Projects that test only these members: a narrowed run leaves one out unless it keeps one of them',
            }),
          ),
          full: Type.Optional(
            Type.Array(Name, {
              minItems: 1,
              description:
                "Members whose tests are most of the suite's: a narrowed run that keeps one keeps every project's shards, since its tests alone outgrow one job",
            }),
          ),
        },
        {
          ...Strict,
          description: "When the suite runs only because of changes to some of the group's members (not all), leave the others' tests out",
        },
      ),
    ),
  },
  {
    ...Strict,
    description:
      'A browser suite runs when the change reaches it or a workspace its test:browser script builds, or when its own `when` holds',
  },
)

const Events = Type.Optional(
  Type.Array(Type.String({minLength: 1}), {
    minItems: 1,
    description: 'The GitHub Actions events the job runs for, full runs included; without it, every event',
  }),
)

const Job = Type.Union([
  Type.Object(
    {
      description: Description,
      when: When,
      shards: Type.Optional(
        Type.Integer({
          minimum: 2,
          description:
            'The workflow runs the job as this many checks, `<job> (0)` to `<job> (N-1)`, its matrix `shard` (the planner lists each; a test keeps it the workflow’s)',
        }),
      ),
      events: Events,
    },
    Strict,
  ),
  Type.Object(
    {
      description: Description,
      events: Events,
      matrix: Type.Array(
        Type.Object(
          {
            name: Type.String({minLength: 1, description: "The entry's name: the check is `<job> (<name>)`"}),
            description: Description,
            when: When,
            with: Type.Record(Type.String({minLength: 1}), Type.String(), {description: 'The matrix values the job reads, such as `os`'}),
          },
          Strict,
        ),
        {minItems: 1},
      ),
    },
    {...Strict, description: 'A matrix job: the entries whose `when` holds, as `include` objects of `name` and `with`'},
  ),
])

const Selection = Type.Record(Name, Type.Union([Type.Literal(true), Type.Array(Type.String({minLength: 1}), {minItems: 1})]), {
  description: "Jobs by ID: `true` for a job, or the names of a matrix job's entries",
})

export const CiRules = Type.Object(
  {
    $schema: Type.Optional(Type.String()),
    description: Description,
    full: Type.Object(
      {
        description: Description,
        events: Type.Array(Type.String({minLength: 1}), {description: 'GitHub Actions events that run everything'}),
        labels: Type.Array(Type.String({minLength: 1}), {description: 'Pull request labels that run everything'}),
      },
      Strict,
    ),
    smoke: Type.Object(
      {
        description: Description,
        events: Type.Array(Type.String({minLength: 1}), {minItems: 1, description: 'GitHub Actions events that run the smoke set'}),
        full: Type.Object(
          {description: Description, when: When},
          {...Strict, description: "When it holds for the event's change (the pushed commit's), everything runs instead"},
        ),
        jobs: Selection,
        suites: Type.Array(Type.String({minLength: 1}), {
          minItems: 1,
          description: 'Browser suites the smoke set runs, in Chromium, together in `browser (rest)`',
        }),
      },
      {
        ...Strict,
        description:
          "The smoke set: for its events, these jobs and suites run whatever their `when` says, on Linux, and nothing else does; a change of documentation alone runs what a pull request's would",
      },
    ),
    release: Type.Object(
      {
        description: Description,
        jobs: Selection,
      },
      {
        ...Strict,
        description:
          "A release's version commit: a push to a release branch whose change from its parent is the version bump alone (`tools version`) runs these jobs, on Linux, and nothing else; any other change there runs everything",
      },
    ),
    platforms: Type.Object(
      {
        description: Description,
        labels: Type.Array(Type.String({minLength: 1}), {description: 'Pull request labels that run the platforms'}),
        when: When,
        jobs: Selection,
        projects: Type.Array(Type.String({minLength: 1}), {
          description: 'Browser projects that run only with the platforms: WebKit. Without them every other suite runs in Chromium alone',
        }),
      },
      {
        ...Strict,
        description:
          'macOS, Windows and WebKit: the jobs and entries listed, browser-macos and the WebKit projects run only in a full run, with one of `labels`, or when `when` holds; then each still needs its own `when`',
      },
    ),
    draft: Type.Object(
      {
        description: Description,
        jobs: Type.Array(Name, {minItems: 1, description: 'The jobs a draft pull request runs, each when its own `when` holds'}),
        only: Type.Array(Name, {description: 'Of those, the jobs that run for drafts alone, in no other plan'}),
      },
      {
        ...Strict,
        description: 'A draft pull request without a `full` label runs only its cheap jobs; marking it ready for review runs its plan',
      },
    ),
    files: Type.Array(FileRule, {
      minItems: 1,
      description:
        'Each changed file’s class: the first rule whose paths match it, or, when none does, code if a workspace or crate contains it or anything reads it, and full otherwise',
    }),
    groups: Type.Record(
      Name,
      Type.Object(
        {description: Description, include: Type.Array(Selector, {minItems: 1}), exclude: Type.Optional(Type.Array(Selector))},
        Strict,
      ),
      {description: 'Named sets of workspaces and crates'},
    ),
    conditions: Type.Record(Name, Type.Object({description: Description, when: When}, Strict), {
      description: 'Named conditions, which `{"if": name}` refers to',
    }),
    jobs: Type.Record(Name, Job, {description: 'The jobs of .github/workflows/ci.yml the plan gates, by job ID'}),
    browser: Type.Object(
      {
        description: Description,
        suites: Type.Record(Type.String({minLength: 1}), Suite, {
          description: 'Browser suites by workspace directory; those without `shards` run together in `browser (rest)`',
        }),
      },
      Strict,
    ),
  },
  Strict,
)

export type CiRules = Static<typeof CiRules>
export type When = Static<typeof When>
