// The facts compatibility gate (docs/contracts/facts.md#the-compatibility-gate): every fact kind that was stable in the
// last release changes only additively, so a library built against that release reads what any later gatherer writes.
// It compares each such kind's schema there, read from Git, with the one in this checkout
// (check-facts-compatibility/compare.mjs), following references into the schemas this repository publishes, each in
// its own revision. Kinds that are new, or were experimental in the release, impose nothing.
//
// The last release is the newest stable `vMAJOR.MINOR.PATCH` tag reachable from HEAD. CI's checkouts are shallow and
// have no tags, so there it asks origin for its release tags and fetches the newest one at or below this checkout's
// release version alone.
// Usage: node tools/scripts/check-facts-compatibility.mjs [--base <revision>]
import {spawnSync} from 'node:child_process'
import {existsSync, readFileSync, readdirSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {compareKind, isExperimental} from './check-facts-compatibility/compare.mjs'
import {schemaPath} from './check-facts-compatibility/references.mjs'

export * from './check-facts-compatibility/compare.mjs'

/** Where each kind's schema is published, `<kind>/v0.json`, beside the envelope's. */
export const factsDirectory = 'packages/schemas/schemas/facts'

/** A stable release tag's `[major, minor, patch]`; undefined for a prerelease or any other tag. */
export function releaseOf(tag) {
  const match = /^v(\d+)\.(\d+)\.(\d+)$/u.exec(tag.trim())
  return match ? match.slice(1).map(Number) : undefined
}

const newer = (a, b) => a[0] - b[0] || a[1] - b[1] || a[2] - b[2]

/** The newest stable release among `tags`, at or below the version `ceiling` when one is given. */
export function newestRelease(tags, ceiling) {
  const limit = ceiling === undefined ? undefined : releaseOf(`v${ceiling.split('-')[0]}`)
  const releases = tags
    .map(tag => ({tag: tag.trim(), version: releaseOf(tag)}))
    .filter(({version}) => version && (!limit || newer(version, limit) <= 0))
    .toSorted((a, b) => newer(b.version, a.version))
  return releases[0]?.tag
}

/** Each kind's schema at `revision`, by kind, as `git` (`{ok, output}`) reads it there; none before facts existed. */
export function schemasAt(git, revision) {
  const listed = git('ls-tree', '-d', '--name-only', `${revision}:${factsDirectory}`)
  const kinds = listed.ok ? listed.output.split('\n').filter(Boolean) : []
  return new Map(
    kinds.map(kind => {
      const shown = git('show', `${revision}:${factsDirectory}/${kind}/v0.json`)
      if (!shown.ok) throw new Error(`Cannot read ${factsDirectory}/${kind}/v0.json at ${revision}`)
      return [kind, JSON.parse(shown.output)]
    }),
  )
}

/** A loader of the schemas this repository publishes, by URL, as they are at `revision` (undefined for none). */
export function documentsAt(git, revision) {
  return url => {
    const path = schemaPath(url)
    const shown = path === undefined ? undefined : git('show', `${revision}:${path}`)
    return shown?.ok ? JSON.parse(shown.output) : undefined
  }
}

/** A loader of the schemas this repository publishes, by URL, as they are in the checkout at `root`. */
export function currentDocuments(root) {
  return url => {
    const path = schemaPath(url)
    return path !== undefined && existsSync(join(root, path)) ? JSON.parse(readFileSync(join(root, path), 'utf8')) : undefined
  }
}

/** Each kind's schema in the checkout at `root`, by kind. */
export function currentSchemas(root) {
  const directory = join(root, factsDirectory)
  return new Map(
    readdirSync(directory, {withFileTypes: true})
      .filter(entry => entry.isDirectory())
      .map(entry => [entry.name, JSON.parse(readFileSync(join(directory, entry.name, 'v0.json'), 'utf8'))]),
  )
}

/**
 * The revision to compare with: `--base`, else the last release. `{revision}` to compare with, `{note}` when there is
 * no release yet, or `{problem}` when there is one this checkout can't see. `version` is the checkout's release
 * version, which bounds the tag a shallow checkout fetches.
 */
export function lastRelease(git, argv, version) {
  const given = argv.indexOf('--base')
  if (given >= 0) return {revision: argv[given + 1]}
  const merged = git('tag', '--merged', 'HEAD', '--list', 'v*')
  const reachable = merged.ok ? newestRelease(merged.output.split('\n')) : undefined
  if (reachable) return {revision: reachable}
  const none = {note: 'No stable release is reachable from HEAD, so no fact kind has a release to stay compatible with'}
  if (git('rev-parse', '--is-shallow-repository').output !== 'true') return none
  const listed = git('ls-remote', '--tags', '--refs', 'origin', 'refs/tags/v*')
  if (!listed.ok) return {problem: "Can't list origin's release tags in this shallow checkout: fetch the tags, or pass --base <revision>"}
  const tag = newestRelease(
    listed.output.split('\n').map(line => line.split('refs/tags/')[1] ?? ''),
    version,
  )
  if (!tag) return none
  const fetched = git('fetch', '--no-tags', '--depth=1', 'origin', `+refs/tags/${tag}:refs/tags/${tag}`)
  return fetched.ok
    ? {revision: tag}
    : {problem: `Can't fetch ${tag}, the last release, into this shallow checkout: fetch it, or pass --base <revision>`}
}

/**
 * The gate's outcome: `{problems, notes}`, each a line to print. `released` and `current` map each kind to its schema
 * in the release (`label`) and now; `loaders` load the published schemas their references name in each
 * (`{loadBefore, loadAfter}`).
 */
export function compatibility(released, current, label, loaders = {}) {
  const problems = [...released].flatMap(([kind, schema]) =>
    compareKind(schema, current.get(kind), loaders).map(({at, message}) => `${kind}: ${at}: ${message}`),
  )
  if (problems.length) {
    const changes = problems.length > 1 ? 'changes' : 'change'
    problems.push(
      `${problems.length} incompatible ${changes} to fact kinds stable in ${label}: a stable kind changes only additively, and a breaking change mints a new kind (docs/contracts/facts.md#kinds)`,
    )
    return {problems, notes: []}
  }
  const stable = [...released.values()].filter(schema => !isExperimental(schema)).length
  if (!stable) return {problems, notes: [`No fact kind was stable in ${label}, so none has a release to stay compatible with`]}
  return {problems, notes: [`Facts: the ${stable} ${stable > 1 ? 'kinds' : 'kind'} stable in ${label} changed only additively`]}
}

/**
 * The whole gate, `git` reading this repository, `current` its kinds' schemas and `load` the checkout's published
 * schemas by URL: `{problems, notes}`.
 */
export function check(git, current, {argv, env, version, load}) {
  const base = lastRelease(git, argv, version)
  if (base.note) return {problems: [], notes: [base.note]}
  if (base.problem) return env.CI ? {problems: [base.problem], notes: []} : {problems: [], notes: [base.problem]}
  if (!git('rev-parse', '--verify', '--quiet', `${base.revision}^{commit}`).ok) {
    return {problems: [`${base.revision} isn't a commit here, so the facts schemas can't be compared with it: fetch it`], notes: []}
  }
  const loaders = {loadBefore: documentsAt(git, base.revision), loadAfter: load}
  return compatibility(schemasAt(git, base.revision), current, base.revision, loaders)
}

/** Git in `root`: `{ok, output}`, a failed command being an answer (no such revision or path), not an error. */
function gitIn(root) {
  return (...args) => {
    const ran = spawnSync('git', args, {cwd: root, encoding: 'utf8'})
    return {ok: ran.status === 0, output: (ran.stdout ?? '').trim()}
  }
}

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const {version} = JSON.parse(readFileSync(join(root, 'packages/schemas/package.json'), 'utf8'))
  const {problems, notes} = check(gitIn(root), currentSchemas(root), {
    argv: process.argv,
    env: process.env,
    version,
    load: currentDocuments(root),
  })
  for (const line of [...notes, ...problems]) console.log(line)
  if (problems.length) process.exitCode = 1
}
