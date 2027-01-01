// Whether a commit is a release's version commit: its change from its parent is what `tools version <version>` writes
// and nothing else (release-bump.ts, changelog-notes.ts). Such a push to a release branch runs the release set
// (.github/ci-rules.json `release`) instead of everything: no code changed since the cut, whose own full run passed.
// The CI planner reads this before any install, so it imports nothing beyond Node, repo.ts and fragment-path.ts; the `release-commit`
// gate, which `quick` runs, then checks the change is exactly what the bump writes (release-commit.ts).
import {isFragmentPath} from './fragment-path.ts'
import {git} from './repo.ts'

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

/** The Ruby SDK's generated reference page, which shows the gem's VERSION (ruby-reference.ts). */
const rubyReference = 'docs/reference/ruby-extractor-sdk.md'

/** The changelog fragments' directory (changelog.ts). */
const fragments = 'changelog.d/'

/** The release version in a root Cargo.toml: `[workspace.package]`'s `version`. */
export function workspaceVersion(cargo: string): string | undefined {
  let table = ''
  for (const line of cargo.split('\n').map(text => text.trim())) {
    const header = /^\[(?<name>[^\]]+)\]/u.exec(line)?.groups?.name
    const version = /^version\s*=\s*"(?<version>[^"]+)"/u.exec(line)?.groups?.version
    if (header !== undefined) table = header
    else if (table === 'workspace.package' && version !== undefined) return version
  }
  return undefined
}

/** Files the bump edits only where the version is: the manifests, the agent prompts' pinned links and the Ruby reference. */
function versionLinesOnly(path: string): boolean {
  const name = path.split('/').at(-1) ?? ''
  return manifests.has(name) || (path.startsWith('docs/agents/') && path.endsWith('.md')) || path === rubyReference
}

/** Why the change from `parent` to HEAD isn't the version bump alone, or undefined when it is. */
export function notVersionBump(root: string, parent: string): string | undefined {
  const from = workspaceVersion(git(root, ['show', `${parent}:./Cargo.toml`]) ?? '')
  const to = workspaceVersion(git(root, ['show', 'HEAD:./Cargo.toml']) ?? '')
  if (!from || !to) return "the release version can't be read on both sides"
  if (from === to) return `the release version is ${to} on both sides`
  if (git(root, ['rev-parse', '--verify', '--quiet', 'HEAD^2']) !== undefined) return 'it is a merge, not a version commit'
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
  if (isFragmentPath(path)) return status === 'D' ? undefined : `${path} is ${status}: the bump only deletes fragments`
  if (path.startsWith(fragments)) return `${path} (${status}) isn't a fragment the bump folds`
  if (status !== 'M' || !versionLinesOnly(path)) return `${path} (${status}) isn't a file the bump edits`
  const diff = git(root, ['diff', '--unified=0', '--no-color', parent, 'HEAD', '--', path])
  if (diff === undefined) return `Git can't compare ${path}`
  return hunkReason(path, diff, from, to)
}

/** Regular-expression text matching `text` literally. */
const literal = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/gu, '\\$&')

/** Whether `after` is `before` with one or more of its `from`s changed to `to`, and nothing else. */
function swapsVersion(before: string, after: string, from: string, to: string): boolean {
  if (before === after || !before.includes(from)) return false
  const gap = `(?:${literal(from)}|${literal(to)})`
  return new RegExp(`^${before.split(from).map(literal).join(gap)}$`, 'u').test(after)
}

/** Why a file's diff isn't lines that swap `from` for `to` and change nothing else, or undefined when it is. */
function hunkReason(path: string, diff: string, from: string, to: string): string | undefined {
  for (const hunk of diff.split(/^@@[^\n]*\n/mu).slice(1)) {
    const lines = hunk.split('\n')
    const removed = lines.filter(line => line.startsWith('-')).map(line => line.slice(1))
    const added = lines.filter(line => line.startsWith('+')).map(line => line.slice(1))
    const stray = added.findIndex((line, index) => !swapsVersion(removed[index] ?? '', line, from, to))
    if (removed.length !== added.length) return `${path} adds or removes lines, not only its version`
    else if (stray !== -1) return `${path} changes a line beyond its version: ${(added[stray] ?? '').trim()}`
  }
  return undefined
}
