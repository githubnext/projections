// Measures typescript-public-api's syntax-first analysis against its checked one, side by side, over revisions of
// repositories and over the synthetic fixtures (docs/design/typescript-public-api-syntax-first.md#measurements). For
// each revision it reports whether each analysis extracted, how many entities each drew, how many of the entities
// both drew differ in their signature, in their contract facts besides `printed`, or in `contract.printed` (both
// having it), how many have `printed` on one side only, how api-compatibility classifies going from the checked
// extraction to the syntax-first one, how many syntax first marked as using a type that didn't resolve, and the time
// and peak memory each took.
//
// Usage:
//   node tools/scripts/typescript-public-api-syntax-first.mjs [targets.json …] [--fixtures] [--bare] [--json out.json]
//
// A targets file lists repositories and revisions:
//   {"targets": [{"name": "self-authoring-sdk", "repository": ".", "revisions": ["HEAD", "v0.12.0"],
//                 "definition": ".github/projections/self-authoring-sdk/projection.json"}]}
// Each target names a projection definition in the repository, whose inputs are read at each revision (a revision
// without it, or without any path its inputs declare, is reported absent; inputs that declare none, the defaults or
// patterns alone, are read), or gives `inputs` itself. A revision is materialized with `git archive` into a
// temporary directory, as the runner materializes one, and its `node_modules` are read from the repository's working
// tree (lent, as the runner lends them), or, with `--bare`, from a directory that has `typescript` alone, as a revision
// whose dependencies nobody installed. `--fixtures` adds the synthetic fixtures
// (packages/sdk/test/typescript-public-api/syntax-first.ts, syntax-first-review.ts and syntax-first-ambient.ts). Build the SDK first
// (`npm run tools -- build packages/sdk`).
//
// Each analysis runs in a child process of its own, so its time and memory are its own. Nothing here touches the
// network, and no repository code runs: TypeScript only reads the sources.
import {execFileSync, spawnSync} from 'node:child_process'
import {cpSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync} from 'node:fs'
import {createRequire} from 'node:module'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {fileURLToPath, pathToFileURL} from 'node:url'

const script = fileURLToPath(import.meta.url)
const repositoryRoot = path.resolve(path.dirname(script), '../..')
const fixturesModule = path.join(repositoryRoot, 'packages/sdk/test/typescript-public-api/syntax-first.ts')
const reviewModule = path.join(repositoryRoot, 'packages/sdk/test/typescript-public-api/syntax-first-review.ts')
const ambientModule = path.join(repositoryRoot, 'packages/sdk/test/typescript-public-api/syntax-first-ambient.ts')
const comparatorFile = path.join(repositoryRoot, 'packages/comparators/api-compatibility/api-compatibility.comparator.yaml')
const MODES = ['checked', 'syntax-first']
/** Bytes in a mebibyte, for peak memory, which `process.resourceUsage` gives in kibibytes. */
const KIB_PER_MIB = 1024
/** The most `git archive` output a revision may be, in bytes. */
const MAX_ARCHIVE_BYTES = 1024 * 1024 * 1024
/** The most names the JSON report lists of those syntax first marked most often, per revision. */
const MAX_EXAMPLES = 20
/** Node's heap limit for each analysis, in MiB: the default a 64-bit Node.js gets on a small machine. */
const HEAP_MIB = 4096

/** One analysis, in a child process: the request file names the context, the mode and where to write the result. */
async function child(requestFile) {
  const {context, mode, out} = JSON.parse(readFileSync(requestFile, 'utf8'))
  const sdk = await import('@githubnext/projections-sdk/extractors/typescript-public-api')
  const started = performance.now()
  let result
  try {
    const pipeline = () => sdk.defaults().after(sdk.TYPESCRIPT_PUBLIC_API.MEMBERS, sdk.printed())
    const {warnings: _, ...extraction} = await sdk.extract(context, pipeline, {mode})
    const entities = Object.fromEntries(
      extraction.entities.map(entity => {
        const {printed, ...contract} = entity.data?.contract ?? {}
        const facts = JSON.stringify(contract)
        return [entity.id, {signature: entity.data?.signature, printed, facts, unresolved: contract.native?.[sdk.UNRESOLVED_FACT]}]
      }),
    )
    result = {ok: true, entities, limitations: extraction.metadata?.limitations ?? [], extraction}
  } catch (error) {
    const failure = sdk.failureOf(error)
    result = {ok: false, summary: failure.summary, first: failure.first}
  }
  result.durationMs = Math.round(performance.now() - started)
  result.maxRssMib = Math.round(process.resourceUsage().maxRSS / KIB_PER_MIB)
  writeFileSync(out, JSON.stringify(result))
}

async function main(argv) {
  const files = argv.filter(arg => !arg.startsWith('--') && !isOptionValue(argv, arg))
  const fixtures = argv.includes('--fixtures')
  const bare = argv.includes('--bare')
  const jsonOut = valueOf(argv, '--json')
  if (!files.length && !fixtures) {
    process.stderr.write(
      'Usage: node tools/scripts/typescript-public-api-syntax-first.mjs [targets.json …] [--fixtures] [--bare] [--json out.json]\n',
    )
    process.exit(2)
  }
  const scratch = realpathSync(mkdtempSync(path.join(tmpdir(), 'syntax-first-')))
  const rows = []
  try {
    const toolchain = bare ? typescriptOnly(scratch) : undefined
    for (const file of files) {
      const {targets} = JSON.parse(readFileSync(file, 'utf8'))
      for (const target of targets) {
        for (const revision of target.revisions) rows.push(await measureRevision(scratch, target, revision, toolchain))
      }
    }
    if (fixtures) {
      const {FIXTURES} = await import(pathToFileURL(fixturesModule).href)
      const {REVIEW_FIXTURES} = await import(pathToFileURL(reviewModule).href)
      const {AMBIENT_FIXTURES} = await import(pathToFileURL(ambientModule).href)
      for (const fixture of [...FIXTURES, ...REVIEW_FIXTURES, ...AMBIENT_FIXTURES]) rows.push(await measureFixture(scratch, fixture))
    }
  } finally {
    rmSync(scratch, {recursive: true, force: true})
  }
  process.stdout.write(`${table(rows)}\n`)
  if (jsonOut) writeFileSync(jsonOut, `${JSON.stringify(rows, null, 2)}\n`)
}

function isOptionValue(argv, arg) {
  const index = argv.indexOf(arg)
  return index > 0 && argv[index - 1] === '--json'
}

function valueOf(argv, option) {
  const index = argv.indexOf(option)
  return index < 0 ? undefined : argv[index + 1]
}

/** A checkout holding only the workspace's `typescript`, for revisions measured as if nothing were installed. */
function typescriptOnly(scratch, name = 'toolchain') {
  const directory = path.join(scratch, name)
  const require = createRequire(path.join(repositoryRoot, 'package.json'))
  mkdirSync(path.join(directory, 'node_modules'), {recursive: true})
  // A copy, as a package manager installs it: the extractor refuses a compiler that resolves outside the checkout.
  cpSync(path.dirname(require.resolve('typescript/package.json')), path.join(directory, 'node_modules/typescript'), {recursive: true})
  return directory
}

const git = (repository, args, options = {}) => execFileSync('git', ['-C', repository, ...args], {maxBuffer: MAX_ARCHIVE_BYTES, ...options})

/** A target's revision: materialized, its definition's inputs read, and each analysis run. */
async function measureRevision(scratch, target, revision, toolchain) {
  const repository = realpathSync(path.resolve(target.repository))
  const name = `${target.name}@${revision}`
  const commit = git(repository, ['rev-parse', '--short', `${revision}^{commit}`], {encoding: 'utf8'}).trim()
  const listed = git(repository, ['ls-tree', '-r', '-z', '--name-only', commit], {encoding: 'utf8'}).split('\0').filter(Boolean)
  const inputs = target.definition ? definitionInputs(repository, commit, target.definition, listed) : target.inputs
  // As the built-in reads a revision from before its inputs were added: none of the paths they declare, no API. Inputs
  // that declare no path (the defaults, or patterns alone) say nothing about it, so the revision is read.
  const declared = inputs === undefined ? [] : declaredPaths(inputs)
  if (inputs === undefined || (declared.length > 0 && !declared.some(file => listed.includes(file)))) return {name, commit, absent: true}
  const present = withoutMissingEntries(inputs, listed)
  const root = path.join(scratch, `${target.name}-${commit}`)
  mkdirSync(root, {recursive: true})
  execFileSync('tar', ['-x', '-C', root], {input: git(repository, ['archive', '--format=tar', commit]), maxBuffer: MAX_ARCHIVE_BYTES})
  try {
    const context = contextFor(root, listed, present, toolchain ?? repository, commit)
    return await compare(name, commit, scratch, context)
  } finally {
    rmSync(root, {recursive: true, force: true})
  }
}

/** `inputs` without the entry points the revision lacks, as the built-in leaves them out (patterns are kept). */
function withoutMissingEntries(inputs, listed) {
  const kept = entries =>
    Object.fromEntries(
      Object.entries(entries).filter(
        ([, file]) => typeof file !== 'string' || file.includes('*') || listed.includes(path.posix.normalize(file)),
      ),
    )
  const {entrypoints} = inputs
  if (entrypoints === undefined || typeof entrypoints === 'string') return inputs
  if (Array.isArray(entrypoints)) {
    return {...inputs, entrypoints: entrypoints.map(item => (typeof item === 'object' && item !== null ? kept(item) : item))}
  }
  return {...inputs, entrypoints: kept(entrypoints)}
}

/** The paths a definition's inputs declare: its tsconfigs and entry points, patterns left out. */
function declaredPaths(value) {
  if (Array.isArray(value)) return value.flatMap(declaredPaths)
  if (typeof value === 'object' && value !== null) return Object.values(value).flatMap(declaredPaths)
  if (typeof value === 'string' && !value.includes('*')) return [path.posix.normalize(value)]
  return []
}

/** The inputs of the definition at `file` in a revision, or none when the revision doesn't have it. */
function definitionInputs(repository, commit, file, listed) {
  if (!listed.includes(file)) return undefined
  const definition = JSON.parse(git(repository, ['show', `${commit}:${file}`], {encoding: 'utf8'}))
  return definition.inputs ?? {}
}

/** Write `files` under `root`, creating their directories. */
function writeAll(root, files) {
  for (const [file, text] of Object.entries(files)) {
    mkdirSync(path.dirname(path.join(root, file)), {recursive: true})
    writeFileSync(path.join(root, file), text)
  }
}

/**
 * A fixture: written, and each analysis run with the repository's `typescript`, or, for one a checkout lends its
 * `node_modules` (`lent`), with a checkout of its own that holds them and a copy of `typescript`.
 */
async function measureFixture(scratch, fixture) {
  const root = path.join(scratch, `fixture-${fixture.id}`)
  writeAll(root, fixture.files)
  const checkout = fixture.lent ? typescriptOnly(scratch, `fixture-${fixture.id}-checkout`) : repositoryRoot
  if (fixture.lent) writeAll(checkout, fixture.lent)
  try {
    const listed = Object.keys(fixture.files).filter(file => !file.startsWith('node_modules/'))
    const context = contextFor(root, listed, fixture.inputs ?? {entrypoints: {'.': 'src/index.ts'}}, checkout, 'fixture')
    return await compare(`fixture ${fixture.id}`, 'fixture', scratch, context)
  } finally {
    rmSync(root, {recursive: true, force: true})
    if (checkout !== repositoryRoot) rmSync(checkout, {recursive: true, force: true})
  }
}

function contextFor(root, files, inputs, checkout, commit) {
  return {
    extractor: 'typescript-public-api',
    files,
    toolchain: {checkout: realpathSync(checkout)},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition: {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs}},
      repository: {root, mode: 'materialized', revision: {kind: 'commit', commit, ref: commit, dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  }
}

/** Run each analysis over `context` in a child process, and compare what they drew. */
async function compare(name, commit, scratch, context) {
  const [checked, syntaxFirst] = MODES.map(mode => {
    const request = path.join(scratch, `${mode}.request.json`)
    const out = path.join(scratch, `${mode}.result.json`)
    writeFileSync(request, JSON.stringify({context, mode, out}))
    const run = spawnSync(process.execPath, [`--max-old-space-size=${HEAP_MIB}`, script, '--child', request], {
      cwd: repositoryRoot,
      encoding: 'utf8',
    })
    try {
      return JSON.parse(readFileSync(out, 'utf8'))
    } catch {
      return {ok: false, summary: `the analysis exited with ${run.status ?? run.signal}: ${(run.stderr ?? '').trim().split('\n').at(-1)}`}
    } finally {
      rmSync(out, {force: true})
    }
  })
  return {
    name,
    commit,
    checked: summary(checked),
    syntaxFirst: summary(syntaxFirst),
    ...differences(checked, syntaxFirst),
    ...(await classified(checked, syntaxFirst)),
  }
}

/** The levels api-compatibility gives the changes from the checked extraction to the syntax-first one, counted and listed. */
async function classified(checked, syntaxFirst) {
  if (!checked.ok || !syntaxFirst.ok) return {}
  const {createRulesRuntime} = await import('@githubnext/projections-comparator-runtime')
  const runtime = createRulesRuntime()
  const rules = new Uint8Array(readFileSync(comparatorFile))
  const output = await runtime.compare(rules, {
    protocolVersion: 0,
    before: checked.extraction,
    after: syntaxFirst.extraction,
    baseline: {},
    options: {},
  })
  const changes = Object.entries(output.metadata?.compatibility?.changes ?? {}).filter(([id]) => !id.startsWith('contains:'))
  const levels = {breaking: 0, additive: 0, compatible: 0, unknown: 0}
  for (const [, change] of changes) levels[change.level] = (levels[change.level] ?? 0) + 1
  const findings = changes
    .filter(([, change]) => change.level !== 'compatible')
    .map(([id, change]) => ({id, level: change.level, reason: change.reason}))
  return {comparator: levels, findings}
}

function summary(result) {
  const entities = result.ok ? Object.keys(result.entities).length : undefined
  const marks = result.ok ? Object.values(result.entities).flatMap(entity => entity.unresolved ?? []) : []
  const marked = result.ok ? Object.values(result.entities).filter(entity => entity.unresolved).length : undefined
  // The names marked most often: what didn't resolve, and how many declarations it reaches.
  const counts = new Map()
  for (const name of marks) counts.set(name, (counts.get(name) ?? 0) + 1)
  const markedNames = Object.fromEntries([...counts].toSorted((a, b) => b[1] - a[1]).slice(0, MAX_EXAMPLES))
  const {summary: why, first, durationMs, maxRssMib} = result
  return {ok: result.ok, entities, marked, markedNames, summary: why, first, durationMs, maxRssMib}
}

/** How the entities both analyses drew differ: in IDs, signatures and printed text, each differing signature listed. */
function differences(checked, syntaxFirst) {
  if (!checked.ok || !syntaxFirst.ok) return {}
  const ids = new Set([...Object.keys(checked.entities), ...Object.keys(syntaxFirst.entities)])
  const both = [...ids].filter(id => checked.entities[id] && syntaxFirst.entities[id])
  const signatures = both.filter(id => checked.entities[id].signature !== syntaxFirst.entities[id].signature)
  const printed = both.filter(id => {
    const [before, after] = [checked.entities[id].printed, syntaxFirst.entities[id].printed]
    return before !== undefined && after !== undefined && before !== after
  })
  // `printed` on one side only says nothing in a comparison, so it's counted apart: syntax first lost it, or gained it.
  const lostPrinted = both.filter(id => checked.entities[id].printed !== undefined && syntaxFirst.entities[id].printed === undefined)
  const gainedPrinted = both.filter(id => checked.entities[id].printed === undefined && syntaxFirst.entities[id].printed !== undefined)
  // The contract facts besides `printed`, the marks syntax first adds (`native`) left out: what the rules compare.
  const withoutNative = text => {
    const {native: _, ...facts} = JSON.parse(text)
    return JSON.stringify(facts)
  }
  const contracts = both.filter(id => withoutNative(checked.entities[id].facts) !== withoutNative(syntaxFirst.entities[id].facts))
  return {
    onlyChecked: [...ids].filter(id => !syntaxFirst.entities[id]).length,
    onlySyntaxFirst: [...ids].filter(id => !checked.entities[id]).length,
    signatureDiffers: signatures.length,
    contractDiffers: contracts.length,
    printedDiffers: printed.length,
    printedLost: lostPrinted.length,
    printedGained: gainedPrinted.length,
    differing: signatures.map(id => ({
      id,
      checked: checked.entities[id].signature,
      syntaxFirst: syntaxFirst.entities[id].signature,
    })),
  }
}

function outcome(side) {
  if (side.ok) return `${side.entities} (${side.marked} marked)`
  else return `fails: ${(side.summary ?? '').slice(0, 60)}`
}

function cost(side) {
  return side.durationMs === undefined ? '' : `${side.durationMs} ms, ${side.maxRssMib} MiB`
}

/** The rows as a Markdown table. */
function table(rows) {
  const header = [
    '| Revision | Checked | Syntax first | Signatures differ | Contracts differ | Printed differs | Printed on one side (lost / gained) | Only checked / only syntax first | Comparator (breaking / unknown / additive / compatible) | Checked cost | Syntax-first cost |',
    '|---|---|---|---|---|---|---|---|---|---|---|',
  ]
  const lines = rows.map(row => {
    if (row.absent) return `| ${row.name} (${row.commit}) | absent | absent | | | | | | | | |`
    const both = row.signatureDiffers !== undefined
    const only = both ? `${row.onlyChecked} / ${row.onlySyntaxFirst}` : ''
    const oneSided = both ? `${row.printedLost} / ${row.printedGained}` : ''
    const levels = row.comparator
    const verdict = levels ? `${levels.breaking} / ${levels.unknown} / ${levels.additive} / ${levels.compatible}` : ''
    return `| ${row.name} (${row.commit}) | ${outcome(row.checked)} | ${outcome(row.syntaxFirst)} | ${row.signatureDiffers ?? ''} | ${row.contractDiffers ?? ''} | ${row.printedDiffers ?? ''} | ${oneSided} | ${only} | ${verdict} | ${cost(row.checked)} | ${cost(row.syntaxFirst)} |`
  })
  return [...header, ...lines].join('\n')
}

if (process.argv[2] === '--child') await child(process.argv[3])
else await main(process.argv.slice(2))
