// Built-ins from public parts (docs/design/built-ins-from-public-parts.md): every built-in extractor and renderer is a thin,
// documented composition of public, typed utilities, so a team can use it as is or compose the same utilities with a
// little code of its own. .built-ins/ declares each built-in's parts, and this checks, per built-in:
//   (a) its library is public: a Go package of a module `go get` resolves from this repository (never `internal` or
//       `main`) with exported names, a Rust library crate, or an export of @githubnext/projections-sdk or of another
//       first-party npm package a release publishes (packages/sdk/scripts/manifest.mjs's NPM_PACKAGES);
//   (b) its entry (the built-in's own code) uses only that public API: no first-party import, crate or module beyond
//       its library, the public SDKs and its declared runtime, and nothing declared beside it in its package;
//   (c) a conformance test composes a convention of its own on top of the built-in's default composition, through the
//       library, without changing the built-in: a test case uses the composition through the library's import, in code
//       the test case runs, not only in a comment, a string or an unused helper (check-built-ins/conformance.mjs);
//   (d) its README has an "Extending" section;
//   (e) for an extractor, its library has an exported factory for each exported stage name, and (f) only its options
//       module reads the definition's inputs (decision 0019; check-built-ins/stages.mjs). Libraries that don't yet are
//       listed in .built-ins/stages-pending.json, which only shrinks as `pending` does.
// Each language's library, entry and test are read by its adapter, check-built-ins/languages/<language>.mjs, which its
// SDK's .sdks/<language>.yaml names (`gate`): a new language is a new adapter, not edits across the check.
// Built-ins without public parts yet are listed under `pending`, a ratchet: an entry is removed once its built-in is
// declared, a stale entry fails, and an entry can never be added (it must be in the base revision's list, or, before
// the list existed, its built-in must exist in the base revision), so every new built-in is made of public parts from the start.
// Usage: node tools/scripts/check-built-ins.mjs [--base <revision>]
import {spawnSync} from 'node:child_process'
import {existsSync, readFileSync, readdirSync, statSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parse} from 'yaml'
import {partsProblems, design, firstPartyScope, npmSdk, registryFile} from './check-built-ins/parts.mjs'
import {baseRevision} from './check-built-ins/base.mjs'
import {registryFromFiles, registryPaths} from './check-built-ins/registry.mjs'
import {scriptImports} from './check-built-ins/sources.mjs'
import {stagesFile, stagesProblems} from './check-built-ins/stages.mjs'
import {NPM_PACKAGES} from '../../packages/sdk/scripts/manifest.mjs'

export * from './check-built-ins/base.mjs'
export * from './check-built-ins/parts.mjs'
export * from './check-built-ins/registry.mjs'
export * from './check-built-ins/sources.mjs'
export * from './check-built-ins/stages.mjs'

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

/**
 * Every problem with the built-ins. `stages` is the stage rules' pending file (its lists), checked when given, and
 * `baseStages` the base revision's, which it may only shrink from.
 */
export function check({builtIns, registry, repo, context, basePending, existedInBase, stages, baseStages}) {
  const declared = registry?.parts ?? {}
  const pending = registry?.pending ?? []
  const known = new Set(builtIns)
  const problems = []
  for (const name of builtIns) {
    if (name in declared && pending.includes(name)) {
      problems.push(`${registryFile}: ${name} declares its parts: remove it from pending`)
    } else if (!(name in declared) && !pending.includes(name)) {
      problems.push(
        `${registryFile}: ${name} is a built-in without declared parts; declare its library, entry, composition and conformance test under parts (${design})`,
      )
    }
  }
  for (const name of Object.keys(declared)) {
    if (!known.has(name)) problems.push(`${registryFile}: ${name} is declared under parts but is not a built-in`)
    else problems.push(...partsProblems(repo, name, declared[name], context))
  }
  const listed = new Set()
  for (const name of pending) {
    if (listed.has(name)) problems.push(`${registryFile}: ${name} is listed twice under pending`)
    listed.add(name)
    if (!known.has(name)) problems.push(`${registryFile}: ${name} is not a built-in; remove it from pending`)
    const added = basePending ? !basePending.includes(name) : existedInBase && !existedInBase(name)
    if (added) {
      problems.push(
        `${registryFile}: ${name} was added to pending; the list only shrinks, so a new built-in is made of public parts from the start (${design})`,
      )
    }
  }
  if (stages) problems.push(...stagesProblems(repo, declared, stages, baseStages))
  return problems
}

/** A JSON file's value, or undefined when it's absent; a file that isn't JSON fails, naming it. */
function readJson(text, path) {
  if (text === undefined) return undefined
  try {
    return JSON.parse(text)
  } catch (error) {
    throw new Error(`${path} isn't valid JSON: ${error.message}`, {cause: error})
  }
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
    directories: path => {
      const directory = join(root, path)
      if (!existsSync(directory) || !statSync(directory).isDirectory()) return []
      return readdirSync(directory, {withFileTypes: true})
        .filter(entry => entry.isDirectory())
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
  // The other first-party npm packages a release publishes, by every specifier their exports give (but the manifest).
  const npmExports = new Set(
    NPM_PACKAGES.filter(directory => directory !== 'packages/sdk').flatMap(directory => {
      const manifest = JSON.parse(repo.read(`${directory}/package.json`) ?? '{}')
      return Object.keys(manifest.exports ?? {})
        .filter(entry => entry !== './package.json' && !entry.includes('*'))
        .map(entry => (entry === '.' ? manifest.name : `${manifest.name}/${entry.slice(2)}`))
    }),
  )
  const context = {
    npmExports,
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
  const paths = registryPaths(
    ['extractors', 'renderers'].flatMap(kind =>
      (repo.list(`${registryFile}/${kind}`) ?? []).map(name => `${registryFile}/${kind}/${name}`),
    ),
  )
  const loaded = registryFromFiles(paths.map(path => [path, repo.read(path)]))
  const registry = loaded.registry
  const revision = baseRevision(git, process.argv, process.env)
  let basePending
  let existedInBase
  let baseStages
  if (revision) {
    const shownStages = git('show', `${revision}:${stagesFile}`)
    baseStages = shownStages.ok ? readJson(shownStages.output, `${stagesFile} at ${revision}`) : undefined
    const legacy = git('show', `${revision}:.built-ins.yaml`)
    const listed = git('ls-tree', '-r', '--name-only', revision, '--', registryFile)
    if (!listed.ok) {
      throw new Error(`Cannot read ${registryFile} at ${revision}; the pending ratchet cannot be checked`)
    }
    const basePaths = registryPaths(listed.output ? listed.output.split('\n') : [])
    if (basePaths.length) {
      const base = registryFromFiles(
        basePaths.map(path => {
          const file = git('show', `${revision}:${path}`)
          if (!file.ok) throw new Error(`Cannot read ${path} at ${revision}`)
          return [path, file.output]
        }),
        {base: true},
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
  const stages = readJson(repo.read(stagesFile), stagesFile) ?? {factories: [], options: []}
  const problems = [...loaded.problems, ...check({builtIns, registry, repo, context, basePending, existedInBase, stages, baseStages})]
  for (const problem of problems) console.log(problem)
  if (problems.length) process.exitCode = 1
  else {
    const done = Object.keys(registry.parts ?? {}).length
    console.log(
      `Built-ins: ${done} of ${builtIns.length} with declared parts; ${(registry.pending ?? []).length} pending in ${registryFile}, which only shrinks`,
    )
    console.log(
      `Stage rules: ${stages.factories.length} libraries pending a factory per stage and ${stages.options.length} reading inputs outside options, in ${stagesFile}, which only shrinks`,
    )
  }
}
