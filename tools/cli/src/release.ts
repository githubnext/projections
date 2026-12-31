// The release commands: `version` (the release version every shipped manifest carries, and the bump that assembles the
// changelog fragments into its notes) and `changelog` (checks those fragments and previews the notes).
import {Cli, z} from 'incur'
import {changelogCommand} from './commands/changelog.ts'
import {versionReport} from './commands/version.ts'
import {guard, next, settle} from './outcome.ts'

const problem = z.object({file: z.string().optional(), line: z.number().optional(), message: z.string()})
const advisories = z
  .object({
    since: z.string().describe("The previous release's tag"),
    findings: z.array(
      z.object({id: z.string(), ecosystem: z.string(), name: z.string(), version: z.string(), allowed: z.boolean(), summary: z.string()}),
    ),
    due: z.array(z.object({ids: z.array(z.string()), revisit: z.string(), reason: z.string(), exit: z.string()})),
    error: z.string().optional(),
  })
  .optional()
  .describe(
    'With a version: advisories in dependencies changed since the previous release, and allowances due to revisit, for the maintainer to weigh; they never fail the bump',
  )

export function releaseCommands(root: string) {
  const version = Cli.command({
    description:
      'The release version every shipped manifest carries (Cargo, the npm workspaces in packages/, their dependencies on each other, both lockfiles): check them, against a release tag with --tag, or set them all',
    hint:
      'Everything in packages/ releases at one version; tools/ and examples/ stay private at 0.0.0. Checking reads files only, so it is cheap; the release workflow runs it with --tag. ' +
      "Setting a version folds the changelog fragments, looking up each entry's credit on GitHub with gh (its pull request's author and co-authors outside the team in changelog.d/credit.json); " +
      "--offline skips that and marks the credit unresolved, which the changelog gate won't let merge. " +
      '--at prepares the release at a known good commit (docs/maintainers/last-known-good.md), such as origin/last-known-good: it refuses one without a green full run of its own, or with any failed run, then branches release/<version> there. ' +
      'Setting a version, and checking one, fails while .deprecations.yaml has an entry due by it. ' +
      'Setting one also lists the advisories OSV knows in dependencies changed since the previous release tag, and the allowances due to revisit, as warnings (decision 0123; --offline skips it). See docs/maintainers/releasing.md.',
    args: z.object({set: z.string().optional().describe('Set every shipped manifest to this version, such as 0.2.0, then check')}),
    options: z.object({
      tag: z.string().optional().describe('Also fail unless this release tag, such as v0.1.0, names the release version'),
      offline: z
        .boolean()
        .optional()
        .describe("With a version: fold without looking each entry's credit up on GitHub, marking it unresolved, for a local preview"),
      at: z
        .string()
        .optional()
        .describe('With a version: prepare it at this commit on main, such as origin/last-known-good, on a new release/<version> branch'),
    }),
    examples: [
      {description: 'Check that every shipped manifest agrees'},
      {options: {tag: 'v0.1.0'}, description: 'Check them against a release tag'},
      {args: {set: '0.2.0'}, description: 'Bump every shipped manifest and both lockfiles, and fold the changelog fragments'},
      {args: {set: '0.2.0'}, options: {offline: true}, description: 'Preview the bump without looking up credit on GitHub'},
      {args: {set: '0.2.0'}, options: {at: 'origin/last-known-good'}, description: 'Prepare the release at the last known good commit'},
    ],
    output: z.object({
      status: z.enum(['pass', 'fail']),
      version: z.string().describe("The release version: the Cargo workspace's"),
      tag: z.string().optional(),
      released: z.object({crates: z.number(), workspaces: z.number()}),
      changed: z.array(z.string()).optional().describe('Files the bump changed'),
      at: z
        .object({commit: z.string(), branch: z.string(), runs: z.array(z.number()).describe('Its full runs that passed')})
        .optional()
        .describe('With --at: the commit the release was prepared at, and the branch it is on'),
      advisories,
      problems: z.array(problem),
      next,
    }),
    run: c => guard(() => settle(versionReport(root, {set: c.args.set, tag: c.options.tag, offline: c.options.offline, at: c.options.at}))),
  })
  return {version, changelog: changelogCommand(root)}
}
