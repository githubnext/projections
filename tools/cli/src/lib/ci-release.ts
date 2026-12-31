// Whether a commit is a release's version commit: its change from its parent is what `tools version <version>` writes
// and nothing else (release-bump.ts, changelog-notes.ts). Such a push to a release branch runs the release set
// (.github/ci-rules.json `release`) instead of everything: no code changed since the cut, whose own full run passed.
import {fragmentDirectory} from './changelog.ts'
import {cargoVersion} from './release.ts'
import {git} from './repo.ts'
import {rubyReferencePage} from './ruby-reference.ts'

/** The manifests whose version lines the bump sets, by file name. */
const manifests = new Set([
  'Cargo.toml',
  'Cargo.lock',
  'package.json',
  'package-lock.json',
  'pyproject.toml',
  'pom.xml',
  'composer.json',
  'mix.exs',
  'version.rb',
  'Directory.Build.props',
])

/** Files the bump edits only where the version is: the manifests, the agent prompts' pinned links and the Ruby reference. */
function versionLinesOnly(path: string): boolean {
  const name = path.split('/').at(-1) ?? ''
  return manifests.has(name) || (path.startsWith('docs/agents/') && path.endsWith('.md')) || path === rubyReferencePage
}

/** Why the change from `parent` to HEAD isn't the version bump alone, or undefined when it is. */
export function notVersionBump(root: string, parent: string): string | undefined {
  const from = cargoVersion(git(root, ['show', `${parent}:./Cargo.toml`]) ?? '')
  const to = cargoVersion(git(root, ['show', 'HEAD:./Cargo.toml']) ?? '')
  if (!from || !to) return "the release version can't be read on both sides"
  if (from === to) return `the release version is ${to} on both sides`
  const listed = git(root, ['diff', '--name-status', '--no-renames', parent, 'HEAD'])
  if (listed === undefined) return `Git can't compare it with ${parent}`
  for (const line of listed.split('\n').filter(Boolean)) {
    const [status = '', path = ''] = line.split('\t')
    const why = fileReason(root, parent, status, path, from, to)
    if (why !== undefined) return why
  }
  return undefined
}

/** Why one changed file isn't part of the bump, or undefined when it is. */
function fileReason(root: string, parent: string, status: string, path: string, from: string, to: string): string | undefined {
  if (path === 'CHANGELOG.md') return status === 'M' ? undefined : `CHANGELOG.md is ${status}, not edited`
  if (path.startsWith(`${fragmentDirectory}/`)) return status === 'D' ? undefined : `${path} is ${status}: the bump only deletes fragments`
  if (status !== 'M' || !versionLinesOnly(path)) return `${path} (${status}) isn't a file the bump edits`
  const diff = git(root, ['diff', '--unified=0', '--no-color', parent, 'HEAD', '--', path])
  if (diff === undefined) return `Git can't compare ${path}`
  const lines = diff.split('\n').filter(line => /^[-+](?![-+]{2} )/u.test(line))
  const stray = lines.find(line => !line.includes(line.startsWith('-') ? from : to))
  if (stray === undefined) return undefined
  else return `${path} changes a line that isn't its version: ${stray.slice(0, 1)} ${stray.slice(1).trim()}`
}
