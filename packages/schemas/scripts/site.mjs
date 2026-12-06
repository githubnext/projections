// The schemas host as a static site for GitHub Pages (docs/maintainers/schema-publishing.md), rebuilt from every
// release tag:
//
//   node scripts/site.mjs --out DIR [--repository PATH] [--releases FILE] [--run ID] [--live (--deployed-run ID | --bootstrap)]
//
// Each release tag, vX.Y.Z or vX.Y.Z-<prerelease>, publishes the schemas committed at that tag
// (packages/schemas/schemas/) as immutable snapshots, `<name>/v<major>/<release>.json`, and each
// `<name>/v<major>.json` is that schema from the newest stable release that has it. Other tags, such as the major
// version tag v0, are ignored, and so is any tag missing from --releases, a file with the tag of each published
// release on a line. Every file comes from a tag, so a rebuild can't change a published snapshot unless a tag moves;
// --live checks for that against the live site's index.json, which lists every file it serves with its SHA-256 and
// the workflow run attempt (--run) that built it. That must be --deployed-run, the run attempt of the latest successful
// deployment, unless this is the first deployment (--bootstrap). Each tag's set passes the same checks as
// publication.mjs, and every `$id` and `$ref` in the site resolves in it. Run `npm run build` first: the schemas' base URL comes from dist.
import {spawnSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync} from 'node:fs'
import {dirname, join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parseReleaseVersion, references, releaseFiles, resolvePointer, setProblems} from './publication.mjs'

const schemasDirectory = 'packages/schemas/schemas/'
const documentation = 'https://github.com/githubnext/projections/blob/main/docs/contracts.md#versioning-and-publishing'

function git(repository, args, input) {
  const result = spawnSync('git', args, {cwd: repository, input, maxBuffer: 1 << 30})
  if (result.error) throw result.error
  if (result.status !== 0) throw new Error(`git ${args.join(' ')} failed: ${result.stderr.toString('utf8').trim()}`)
  return result.stdout
}

const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')

/** Semantic version precedence: negative when `a` comes before `b`. Stable releases follow their prereleases. */
export function compareVersions(a, b) {
  const parse = version => {
    const dash = version.indexOf('-')
    const core = (dash === -1 ? version : version.slice(0, dash)).split('.').map(Number)
    return {core, prerelease: dash === -1 ? [] : version.slice(dash + 1).split('.')}
  }
  const [x, y] = [parse(a), parse(b)]
  for (let index = 0; index < 3; index++) if (x.core[index] !== y.core[index]) return x.core[index] - y.core[index]
  if (!x.prerelease.length || !y.prerelease.length) return y.prerelease.length - x.prerelease.length
  for (let index = 0; index < Math.max(x.prerelease.length, y.prerelease.length); index++) {
    const [p, q] = [x.prerelease[index], y.prerelease[index]]
    if (p === undefined) return -1
    if (q === undefined) return 1
    if (p === q) continue
    const [pNumeric, qNumeric] = [/^\d+$/u.test(p), /^\d+$/u.test(q)]
    if (pNumeric && qNumeric) return Number(p) - Number(q)
    if (pNumeric !== qNumeric) return pNumeric ? -1 : 1
    return p < q ? -1 : 1
  }
  return 0
}

/** A release tag's version, or undefined for any other tag. */
function releaseTag(tag) {
  const release = parseReleaseVersion(tag)
  return release && tag === `v${release.version}` ? {tag, ...release} : undefined
}

/** The release tags in `repository` (`v0.2.0`, `v0.3.0-beta.1`), oldest version first. */
export function releaseTags(repository) {
  return git(repository, ['for-each-ref', '--format=%(refname:strip=2)', 'refs/tags/'])
    .toString('utf8')
    .split('\n')
    .flatMap(tag => releaseTag(tag) ?? [])
    .toSorted((a, b) => compareVersions(a.version, b.version))
}

/** The schemas committed at `tag`, as `{path, bytes}` relative to the schemas directory. */
export function tagSchemas(repository, tag) {
  const entries = git(repository, ['ls-tree', '-r', '-z', `refs/tags/${tag}`, '--', schemasDirectory])
    .toString('utf8')
    .split('\0')
    .filter(Boolean)
    .map(line => {
      const tab = line.indexOf('\t')
      const [, type, object] = line.slice(0, tab).split(' ')
      return {type, object, path: line.slice(tab + 1)}
    })
    .filter(({type, path}) => type === 'blob' && path.endsWith('.json'))
  if (!entries.length) return []
  const output = git(repository, ['cat-file', '--batch'], `${entries.map(({object}) => object).join('\n')}\n`)
  let offset = 0
  return entries
    .map(({path}) => {
      const newline = output.indexOf(0x0a, offset)
      const size = Number(output.subarray(offset, newline).toString('latin1').split(' ')[2])
      const bytes = output.subarray(newline + 1, newline + 1 + size)
      offset = newline + 1 + size + 1
      return {path: path.slice(schemasDirectory.length), bytes}
    })
    .toSorted((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0))
}

/**
 * The site for every release tag in `repository`: `files` maps each path below `base` to its bytes, the release it
 * comes from and whether it's a snapshot. `problems` are reasons not to publish it; `notes` are worth reporting.
 * With `published`, the tags of published releases, any other tag is left out: a tag is pushed before its release is
 * proved and approved, and may never be.
 */
export function buildSite(repository, base, {published} = {}) {
  const problems = []
  const notes = []
  const releases = []
  const files = new Map()
  const current = new Map()
  const tags = releaseTags(repository)
  if (published) {
    const names = new Set(tags.map(({tag}) => tag))
    for (const tag of published) {
      if (releaseTag(tag) && !names.has(tag)) problems.push(`${tag} is a published release, but its tag isn't here`)
    }
  }
  for (const {tag, version, prerelease} of tags) {
    if (published && !published.has(tag)) {
      notes.push(`${tag} isn't a published release, so it's left out`)
      continue
    }
    const set = tagSchemas(repository, tag)
    if (!set.length) {
      notes.push(`${tag} has no schemas in ${schemasDirectory}, so it publishes nothing`)
      continue
    }
    problems.push(...setProblems(set, base).map(problem => `${tag}: ${problem}`))
    const release = releaseFiles(set, tag)
    for (const {path, bytes} of release.snapshots) files.set(path, {bytes, release: version, snapshot: true})
    // Oldest first, so the newest stable release that has a schema provides it.
    for (const {path, bytes} of release.current) current.set(path, {bytes, release: version, snapshot: false})
    releases.push({tag, version, prerelease})
  }
  for (const [path, file] of current) files.set(path, file)
  const sorted = new Map([...files].toSorted(([a], [b]) => (a < b ? -1 : 1)))

  const parsed = new Map()
  const parse = path => {
    if (!parsed.has(path)) {
      try {
        parsed.set(path, JSON.parse(sorted.get(path).bytes.toString('utf8')))
      } catch {
        parsed.set(path, undefined) // setProblems has already reported it.
      }
    }
    return parsed.get(path)
  }
  const prereleases = new Set(releases.filter(({prerelease}) => prerelease).map(({version}) => version))
  for (const [path, file] of sorted) {
    const schema = parse(path)
    if (!schema || typeof schema !== 'object') continue
    for (const url of new Set([schema.$id, ...references(schema)])) {
      if (typeof url !== 'string') continue
      const [document, fragment = ''] = url.split('#')
      if (!document.startsWith(base)) continue
      const target = document.slice(base.length)
      let missing
      if (!sorted.has(target)) missing = `${document}, which isn't in the site`
      else if (fragment && resolvePointer(parse(target), fragment) === undefined) missing = `${url}, which doesn't resolve in the site`
      if (!missing) continue
      // A prerelease names schemas and definitions at their IDs that only a stable release publishes there.
      if (file.snapshot && prereleases.has(file.release)) notes.push(`${path} names ${missing} until a stable release publishes it`)
      else problems.push(`${path} names ${missing}`)
    }
  }
  return {base, releases, files: sorted, problems, notes}
}

/** The site's index.json: the workflow run attempt that built it, its releases and every file it serves, with SHA-256 digests. */
export function siteManifest(site) {
  return {
    base: site.base,
    documentation,
    ...(site.run ? {run: site.run} : {}),
    releases: site.releases.toReversed().map(({version, prerelease}) => ({version, prerelease})),
    files: [...site.files].map(([path, {bytes, release, snapshot}]) => ({path, release, snapshot, sha256: sha256(bytes)})),
  }
}

/**
 * Why `site` can't replace the live site at its base: a snapshot already published there would change or
 * disappear, or the live site's inventory can't be trusted. The inventory is the live index.json, which must come
 * from `deployedRun`, the workflow run attempt (`<run>-<attempt>`) of the latest successful deployment: the CDN in front of the site caches it
 * for up to ten minutes, so an older copy is read again after `delay` milliseconds, `attempts` times in all. Without
 * a deployment there's no inventory, and only `bootstrap`, the first deployment, may go on.
 */
export async function liveProblems(
  site,
  {deployedRun, bootstrap = false, fetchUrl = fetch, attempts = 13, delay = 60_000, wait = setTimeout} = {},
) {
  const url = new URL('index.json', site.base)
  if (bootstrap) {
    return deployedRun
      ? {problems: [`run attempt ${deployedRun} has already deployed the site; bootstrap is only for the first deployment`], notes: []}
      : {problems: [], notes: ['The first deployment: nothing is published yet to compare']}
  }
  if (!deployedRun) {
    return {problems: ['No deployment of the site was found to compare with; run the first deployment with bootstrap'], notes: []}
  }
  let published
  for (let attempt = 1; attempt <= attempts; attempt++) {
    if (attempt > 1) {
      await new Promise(done => {
        wait(done, delay)
      })
    }
    let response
    try {
      response = await fetchUrl(url, {signal: AbortSignal.timeout(30_000)})
    } catch (error) {
      return {problems: [`${url} couldn't be read: ${error.cause?.code ?? error.message}`], notes: []}
    }
    if (!response.ok && response.status !== 404) return {problems: [`${url} returned ${response.status}`], notes: []}
    published = response.ok ? await response.json() : undefined
    if (String(published?.run) === String(deployedRun)) break
    console.log(`${url} is ${published ? `from run attempt ${published.run}` : 'missing'}, not ${deployedRun}; reading it again`)
  }
  if (String(published?.run) !== String(deployedRun)) {
    return {
      problems: [
        `${url} is ${published ? `from run attempt ${published.run}` : 'missing'}, not from ${deployedRun}, which deployed the site`,
      ],
      notes: [],
    }
  }
  const problems = []
  for (const {path, sha256: digest, snapshot} of published.files ?? []) {
    if (!snapshot) continue
    const file = site.files.get(path)
    if (!file) problems.push(`${path} is published, but this site doesn't have it; snapshots are never removed`)
    else if (sha256(file.bytes) !== digest) problems.push(`${path} is published with different content; snapshots are immutable`)
  }
  return {problems, notes: []}
}

const escape = text =>
  String(text).replaceAll(/[&<>"']/gu, character => ({'&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'})[character])

/** The site's index.html: each schema at its ID, with its snapshots, newest first. */
export function siteIndex(site) {
  const schemas = new Map()
  for (const [path, {release, snapshot}] of site.files) {
    const id = snapshot ? path.replace(/\/[^/]+\.json$/u, '.json') : path
    const entry = schemas.get(id) ?? {current: undefined, snapshots: []}
    if (snapshot) entry.snapshots.push({path, release})
    else entry.current = release
    schemas.set(id, entry)
  }
  const stable = site.releases.findLast(({prerelease}) => !prerelease)
  const items = [...schemas]
    .toSorted(([a], [b]) => (a < b ? -1 : 1))
    .map(([id, {current, snapshots}]) => {
      const heading = current
        ? `<a href="${escape(id)}"><code>${escape(id)}</code></a> <span class="release">${escape(current)}</span>`
        : `<code>${escape(id)}</code> <span class="release">no stable release yet</span>`
      const links = snapshots
        .toSorted((a, b) => compareVersions(b.release, a.release))
        .map(({path, release}) => `<a href="${escape(path)}">${escape(release)}</a>`)
        .join(', ')
      return `      <li>${heading}<br><span class="snapshots">Snapshots: ${links}</span></li>`
    })
  return `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <meta name="viewport" content="width=device-width, initial-scale=1">
    <title>Projections JSON Schemas</title>
    <style>
      body { font: 16px/1.5 system-ui, sans-serif; max-width: 60rem; margin: 2rem auto; padding: 0 1rem; color: #1f2328; }
      a { color: #0969da; }
      li { margin: 0.5rem 0; }
      .release, .snapshots { color: #59636e; font-size: 0.9em; }
    </style>
  </head>
  <body>
    <h1>Projections JSON Schemas</h1>
    <p>
      Each schema's ID, <code>&lt;name&gt;/v&lt;major&gt;.json</code>, is that schema from the newest stable release.
      Every release also publishes an immutable snapshot, <code>&lt;name&gt;/v&lt;major&gt;/&lt;release&gt;.json</code>.
      See <a href="${escape(documentation)}">Versioning and publishing</a>.
    </p>
    <p>
      ${stable ? `Newest stable release: ${escape(stable.version)}.` : 'No stable release yet.'}
      <a href="index.json">index.json</a> lists every file with its SHA-256.
    </p>
    <ul>
${items.join('\n')}
    </ul>
  </body>
</html>
`
}

/** Writes `site` to `out`, which must be empty or not exist, with index.html, index.json, CNAME and .nojekyll. */
export function writeSite(site, out) {
  if (existsSync(out) && readdirSync(out).length) throw new Error(`${out} isn't empty`)
  for (const [path, {bytes}] of site.files) {
    mkdirSync(dirname(join(out, path)), {recursive: true})
    writeFileSync(join(out, path), bytes)
  }
  mkdirSync(out, {recursive: true})
  writeFileSync(join(out, 'index.json'), `${JSON.stringify(siteManifest(site), null, 2)}\n`)
  writeFileSync(join(out, 'index.html'), siteIndex(site))
  writeFileSync(join(out, 'CNAME'), `${new URL(site.base).host}\n`)
  writeFileSync(join(out, '.nojekyll'), '')
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  const option = name => {
    const index = process.argv.indexOf(name)
    return index === -1 ? undefined : process.argv[index + 1]
  }
  const out = option('--out')
  if (!out) {
    throw new Error(
      'usage: node scripts/site.mjs --out DIR [--repository PATH] [--releases FILE] [--run ID] [--live (--deployed-run ID | --bootstrap)]',
    )
  }
  const {schemaBaseUrl} = await import('../dist/index.js')
  const releases = option('--releases')
  const published = releases
    ? new Set(
        readFileSync(releases, 'utf8')
          .split('\n')
          .map(line => line.trim())
          .filter(Boolean),
      )
    : undefined
  const site = buildSite(resolve(option('--repository') ?? '.'), schemaBaseUrl, {published})
  site.run = option('--run')
  if (process.argv.includes('--live')) {
    const live = await liveProblems(site, {deployedRun: option('--deployed-run'), bootstrap: process.argv.includes('--bootstrap')})
    site.problems.push(...live.problems)
    site.notes.push(...live.notes)
  }
  const annotate = (level, message) => (process.env.GITHUB_ACTIONS === 'true' ? `::${level}::${message}` : message)
  for (const note of site.notes) console.log(annotate('notice', note))
  if (site.problems.length) {
    for (const problem of site.problems) console.error(annotate('error', problem))
    process.exit(1)
  }
  writeSite(site, out)
  const snapshots = [...site.files.values()].filter(({snapshot}) => snapshot).length
  console.log(
    `${site.releases.length} releases: ${snapshots} snapshots and ${site.files.size - snapshots} schemas at their IDs in ${out}, for ${site.base}`,
  )
}
