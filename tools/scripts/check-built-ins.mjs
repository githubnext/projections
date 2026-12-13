// Decomposable built-ins (docs/design/decomposable-built-ins.md): every built-in extractor and renderer is a thin,
// documented composition of public, typed utilities, so a team can use it as is or compose the same utilities with a
// little code of its own. .built-ins/ declares each decomposed built-in's parts, and this checks, per built-in:
//   (a) its library is public: a Go package of a module `go get` resolves from this repository (never `internal` or
//       `main`) with exported names, a Rust library crate, or an export of @githubnext/projections-sdk;
//   (b) its entry (the built-in's own code) uses only that public API: no first-party import, crate or module beyond
//       its library, the public SDKs and its declared runtime, and nothing declared beside it in its package;
//   (c) a conformance test composes a convention of its own on top of the built-in's default composition, through the
//       library, without changing the built-in;
//   (d) its README has an "Extending" section.
// Built-ins not yet decomposed are listed under `pending`, a ratchet: an entry is removed once its built-in is
// declared, a stale entry fails, and an entry can never be added (it must be in the base revision's list, or, before
// the list existed, its built-in must exist in the base revision), so every new built-in is decomposable from the start.
// Usage: node tools/scripts/check-built-ins.mjs [--base <revision>]
import {spawnSync} from 'node:child_process'
import {existsSync, readFileSync, readdirSync, statSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parse} from 'yaml'
import {decompositionProblems, design, firstPartyScope, npmSdk, registryFile} from './check-built-ins/decomposition.mjs'
import {scriptImports} from './check-built-ins/sources.mjs'

export * from './check-built-ins/decomposition.mjs'
export * from './check-built-ins/sources.mjs'

/**
 * Collect the per-built-in declarations. The filename owns exactly one identity, so separate decompositions edit
 * separate files. Reject malformed or misplaced declarations before using them to establish the ratchet.
 */
export function registryFromFiles(files) {
  const registry = {decomposed: {}, pending: []}
  const problems = []
  for (const [path, text] of files) {
    const match = /^\.built-ins\/(extractors|renderers)\/([a-z0-9]+(?:-[a-z0-9]+)*)\.yaml$/u.exec(path)
    if (!match) {
      problems.push(`${path}: expected .built-ins/<extractors|renderers>/<id>.yaml`)
      continue
    }
    const name = `${match[1]}/${match[2]}`
    let file
    try {
      file = parse(text)
    } catch (error) {
      problems.push(`${path}: invalid YAML: ${error.message}`)
      continue
    }
    if (
      !file ||
      typeof file !== 'object' ||
      Array.isArray(file) ||
      !file.decomposed ||
      typeof file.decomposed !== 'object' ||
      Array.isArray(file.decomposed) ||
      !Array.isArray(file.pending) ||
      Object.keys(file).some(key => key !== 'decomposed' && key !== 'pending')
    ) {
      problems.push(`${path}: expected decomposed and pending`)
      continue
    }
    const declared = Object.keys(file.decomposed)
    if (declared.length + file.pending.length !== 1 || (declared[0] ?? file.pending[0]) !== name) {
      problems.push(`${path}: declare exactly ${name}, either decomposed or pending`)
      continue
    }
    if (declared.length) registry.decomposed[name] = file.decomposed[name]
    else registry.pending.push(name)
  }
  return {registry, problems}
}

// ---------------------------------------------------------------------------------------------------------------------
// The built-ins.

/** `extractors/<id>` for each crate the catalog registers (`projections_extractor_<id> => <timeout>`). */
export function extractorBuiltIns(catalogSource) {
  return [...catalogSource.matchAll(/^\s+projections_extractor_(\w+)\s*=>/gmu)].map(([, name]) => `extractors/${name.replaceAll('_', '-')}`)
}

/** `renderers/<id>` for each built-in renderer workspace the Inspector bundles (not the SDK or testing workspaces). */
export function rendererBuiltIns(inspectorManifest) {
  const infrastructure = new Set(['sdk', 'kit', 'testing', 'harness'])
  return Object.keys({...inspectorManifest.dependencies, ...inspectorManifest.devDependencies})
    .filter(name => name.startsWith(`${firstPartyScope}renderer-`))
    .map(name => name.slice(`${firstPartyScope}renderer-`.length))
    .filter(id => !infrastructure.has(id))
    .map(id => `renderers/${id}`)
}

export function check({builtIns, registry, repo, context, basePending, existedInBase}) {
  const decomposed = registry?.decomposed ?? {}
  const pending = registry?.pending ?? []
  const known = new Set(builtIns)
  const problems = []
  for (const name of builtIns) {
    if (name in decomposed && pending.includes(name)) {
      problems.push(`${registryFile}: ${name} is decomposed: remove it from pending`)
    } else if (!(name in decomposed) && !pending.includes(name)) {
      problems.push(
        `${registryFile}: ${name} is a built-in without a decomposition; declare its library, entry, composition and conformance test under decomposed (${design})`,
      )
    }
  }
  for (const name of Object.keys(decomposed)) {
    if (!known.has(name)) problems.push(`${registryFile}: ${name} is declared under decomposed but is not a built-in`)
    else problems.push(...decompositionProblems(repo, name, decomposed[name], context))
  }
  const listed = new Set()
  for (const name of pending) {
    if (listed.has(name)) problems.push(`${registryFile}: ${name} is listed twice under pending`)
    listed.add(name)
    if (!known.has(name)) problems.push(`${registryFile}: ${name} is not a built-in; remove it from pending`)
    const added = basePending ? !basePending.includes(name) : existedInBase && !existedInBase(name)
    if (added) {
      problems.push(
        `${registryFile}: ${name} was added to pending; the list only shrinks, so a new built-in is decomposable from the start (${design})`,
      )
    }
  }
  return problems
}

// ---------------------------------------------------------------------------------------------------------------------

/** The repository on disk. */
export function diskRepository(root) {
  return {
    read: path => {
      const file = join(root, path)
      return existsSync(file) && statSync(file).isFile() ? readFileSync(file, 'utf8') : undefined
    },
    list: path => {
      const directory = join(root, path)
      if (!existsSync(directory) || !statSync(directory).isDirectory()) return undefined
      return readdirSync(directory, {withFileTypes: true})
        .filter(entry => entry.isFile())
        .map(entry => entry.name)
    },
  }
}

/**
 * Git in the repository: `{ok, output}`. A command that fails is an answer here (no such revision or path), never an
 * error to hide, so its status is the outcome.
 */
function gitIn(root) {
  return (...args) => {
    const ran = spawnSync('git', args, {cwd: root, encoding: 'utf8'})
    return {ok: ran.status === 0, output: ran.stdout.trim()}
  }
}

/**
 * The revision to compare the ratchet with: `--base`, else the merge base with origin/main, else the first parent (a
 * merge commit's, as CI checks out a pull request). CI's shallow checkouts have neither, so there it fetches the base
 * branch's tip (the pull request's, else main) and compares with that: the list may only shrink from what it holds.
 */
function baseRevision(git, argv, environment) {
  const given = argv.indexOf('--base')
  if (given >= 0) return argv[given + 1]
  const head = git('rev-parse', 'HEAD')
  const mergeBase = git('merge-base', 'HEAD', 'origin/main')
  if (mergeBase.ok && mergeBase.output !== head.output) return mergeBase.output
  const first = git('rev-parse', '--verify', '--quiet', 'HEAD^')
  if (first.ok) return first.output
  if (!environment.CI) return ''
  const branch = environment.GITHUB_BASE_REF || 'main'
  const fetched = git('fetch', '--no-tags', '--depth=1', 'origin', branch)
  const tip = git('rev-parse', '--verify', '--quiet', 'FETCH_HEAD')
  return fetched.ok && tip.ok ? tip.output : ''
}

/**
 * The first-party specifiers the SDK publishes: those its sources import or re-export (`@githubnext/projections-
 * renderer-kit/react`, …), read from `files`, each `[path, text]`.
 */
export function sdkSpecifiers(files) {
  const out = new Set()
  for (const [, text] of files) {
    for (const specifier of scriptImports(text)) {
      if (specifier.startsWith(firstPartyScope)) out.add(specifier)
    }
  }
  return out
}

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const git = gitIn(root)
  const repo = diskRepository(root)
  const builtIns = [
    ...extractorBuiltIns(repo.read('packages/extractors/catalog/src/lib.rs') ?? ''),
    ...rendererBuiltIns(JSON.parse(repo.read('packages/host/inspector/package.json') ?? '{}')),
  ]
  const sdk = JSON.parse(repo.read('packages/sdk/package.json') ?? '{}')
  const sdkSources = git('ls-files', '--', 'packages/sdk/src')
    .output.split('\n')
    .filter(path => /\.[cm]?[jt]sx?$/u.test(path))
    .map(path => [path, repo.read(path) ?? ''])
  const context = {
    sdkExports: sdk.exports ?? {},
    // The workspace entries the SDK bundles and publishes under its own name (renderer SDK, kit, testing, schemas).
    sdkBundled: new Set([
      ...sdkSpecifiers(sdkSources),
      ...Object.keys(sdk.exports ?? {})
        // Every export but the manifest and the patterns (`./fonts/*.woff2`), stylesheets included.
        .filter(entry => entry !== './package.json' && !entry.includes('*'))
        .map(entry => (entry === '.' ? npmSdk : `${npmSdk}/${entry.slice(2)}`)),
    ]),
  }
  const paths = ['extractors', 'renderers'].flatMap(kind =>
    (repo.list(`${registryFile}/${kind}`) ?? []).map(name => `${registryFile}/${kind}/${name}`),
  )
  const loaded = registryFromFiles(paths.map(path => [path, repo.read(path)]))
  const registry = loaded.registry
  const revision = baseRevision(git, process.argv, process.env)
  let basePending
  let existedInBase
  if (revision) {
    const legacy = git('show', `${revision}:.built-ins.yaml`)
    const listed = git('ls-tree', '-r', '--name-only', revision, '--', registryFile)
    if (!listed.ok) {
      throw new Error(`Cannot read ${registryFile} at ${revision}; the pending ratchet cannot be checked`)
    }
    if (listed.output) {
      const base = registryFromFiles(
        listed.output.split('\n').map(path => {
          const file = git('show', `${revision}:${path}`)
          if (!file.ok) throw new Error(`Cannot read ${path} at ${revision}`)
          return [path, file.output]
        }),
      )
      if (base.problems.length) {
        throw new Error(`Invalid base registry at ${revision}: ${base.problems.join('; ')}`)
      }
      basePending = base.registry.pending
    } else if (legacy.ok) basePending = parse(legacy.output)?.pending ?? []
    else {
      // Before the list existed, the base revision's built-ins as its catalog and Inspector named them.
      const shown = path => {
        const file = git('show', `${revision}:${path}`)
        return file.ok ? file.output : ''
      }
      const base = new Set([
        ...extractorBuiltIns(shown('packages/extractors/catalog/src/lib.rs')),
        ...rendererBuiltIns(JSON.parse(shown('packages/host/inspector/package.json') || '{}')),
      ])
      existedInBase = name => base.has(name)
    }
  } else if (process.env.CI) {
    console.log(`No base revision to compare ${registryFile} with: fetch the base branch, or pass --base <revision>`)
    process.exitCode = 1
  } else console.log(`No base revision to compare ${registryFile} with, so additions to pending go unchecked`)
  const problems = [...loaded.problems, ...check({builtIns, registry, repo, context, basePending, existedInBase})]
  for (const problem of problems) console.log(problem)
  if (problems.length) process.exitCode = 1
  else {
    const done = Object.keys(registry.decomposed ?? {}).length
    console.log(
      `Built-ins: ${done} of ${builtIns.length} decomposed; ${(registry.pending ?? []).length} pending in ${registryFile}, which only shrinks`,
    )
  }
}
