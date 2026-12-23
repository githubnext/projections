// Measures what putting `typescript-public-api/printed` in defaults() does to api-compatibility's levels, on this
// repository's own TypeScript packages over their history. Not a test: run by hand, prints JSON.
//
//   node test/typescript-public-api/measure-printed.ts <out.json> [package...]
import {execFileSync} from 'node:child_process'
import {mkdirSync, rmSync, writeFileSync} from 'node:fs'
import path from 'node:path'
import {fileURLToPath} from 'node:url'
import {createRulesRuntime} from '@githubnext/projections-comparator-runtime'
import {readFileSync} from 'node:fs'
import {
  analyze,
  defaults,
  type Extraction,
  type ExtractorContext,
  printed,
  run,
} from '@githubnext/projections-sdk/extractors/typescript-public-api'

const repo = fileURLToPath(new URL('../../../../', import.meta.url))
const runtime = createRulesRuntime()
const rules = new Uint8Array(readFileSync(path.join(repo, 'packages/comparators/api-compatibility/api-compatibility.comparator.yaml')))

const git = (...args: string[]) => execFileSync('git', ['-C', repo, ...args], {encoding: 'utf8', maxBuffer: 1 << 28})

interface Change {
  readonly kind: string
  readonly level: string | undefined
  readonly rules: string[]
}

const bare = ({warnings: _, ...extraction}: Extraction & {warnings?: unknown}): Extraction => extraction

async function compare(rawBefore: Extraction, rawAfter: Extraction): Promise<Map<string, Change>> {
  const before = bare(rawBefore)
  const after = bare(rawAfter)
  const output = (await runtime.compare(rules, {protocolVersion: 0, before, after, baseline: {}, options: {}})) as any
  const levels = output?.metadata?.compatibility?.changes ?? {}
  const had = new Set(before.entities.map(entity => entity.id))
  const has = new Set(after.entities.map(entity => entity.id))
  const found = new Map<string, Change>()
  for (const change of output?.changes ?? []) {
    const id = change.id ?? change.entity?.id ?? change.after?.id ?? change.before?.id
    const verdict = levels[id]
    const findings = verdict?.findings ?? []
    found.set(id, {
      kind: had.has(id) ? (has.has(id) ? 'modified' : 'removed') : 'added',
      level: verdict?.level,
      rules: findings.map((finding: any) => finding.rule ?? finding.id).filter(Boolean),
    })
  }
  return found
}

/** One commit's package written to a scratch directory, with the checkout's node_modules beside it. */
function materialize(commit: string, pkg: string, root: string): string[] {
  mkdirSync(root, {recursive: true})
  const archive = execFileSync('git', ['-C', repo, 'archive', commit, '--', pkg, 'tsconfig.base.json', 'package.json'], {
    maxBuffer: 1 << 28,
  })
  execFileSync('tar', ['-x', '-C', root], {input: archive})
  const prefix = path.relative(repo, root)
  return git('ls-tree', '-r', '--name-only', commit, '--', pkg, 'tsconfig.base.json', 'package.json')
    .split('\n')
    .filter(Boolean)
    .map(file => `${prefix}/${file}`)
}

async function extractBoth(commit: string, pkg: string, scratch: string) {
  // One path for every commit: a class with private members prints the file declaring it.
  const root = path.join(scratch, 'tree')
  rmSync(root, {recursive: true, force: true})
  const files = materialize(commit, pkg, root)
  const prefix = path.relative(repo, root)
  const definition = {id: 'api', extractor: 'typescript-public-api', renderer: 'api', inputs: {tsconfig: `${prefix}/${pkg}/tsconfig.json`}}
  const context: ExtractorContext = {
    extractor: 'typescript-public-api',
    files,
    toolchain: {checkout: repo},
    input: {
      protocolVersion: 0,
      projection: {id: 'api', definition},
      repository: {root: repo, mode: 'materialized', revision: {kind: 'commit', commit, ref: commit, dirty: false}},
      capabilities: {trusted: false, network: false},
    },
  }
  const analysis = await analyze(context)
  const without = await run(analysis, defaults())
  const withPrinted = await run(analysis, defaults().after(defaults().stages.at(-1)!.name, printed()))
  rmSync(root, {recursive: true, force: true})
  return {without, withPrinted}
}

const out = process.argv[2] ?? '/tmp/measure-printed.json'
const plan: {pkg: string; count: number; stride: number}[] = JSON.parse(process.env.PLAN ?? '[]')
const scratch = path.join(repo, '.measure-printed', path.basename(out, '.json'))
mkdirSync(scratch, {recursive: true})
const results: any[] = []
for (const {pkg, count, stride} of plan) {
  const all = git('log', '--format=%H', '--no-merges', '--', `${pkg}/src`).split('\n').filter(Boolean)
  const commits = all
    .filter((_, index) => index % stride === 0)
    .slice(0, count)
    .reverse()
  let previous: Awaited<ReturnType<typeof extractBoth>> | undefined
  let previousCommit = ''
  for (const commit of commits) {
    let current: Awaited<ReturnType<typeof extractBoth>> | undefined
    try {
      current = await extractBoth(commit, pkg, scratch)
    } catch (error) {
      results.push({pkg, stride, commit, error: String(error instanceof Error ? error.message : error).slice(0, 300)})
      previous = undefined
      continue
    }
    try {
      // Upgrade: the same revision with and without the fact is no change.
      const self = await compare(current.without, current.withPrinted)
      if (previous) {
        const a = await compare(previous.without, current.without)
        const b = await compare(previous.withPrinted, current.withPrinted)
        const upgrade = await compare(previous.without, current.withPrinted)
        const downgrade = await compare(previous.withPrinted, current.without)
        results.push({
          pkg,
          stride,
          before: previousCommit,
          after: commit,
          entities: current.without.entities.length,
          printedOn: current.withPrinted.entities.filter(entity => (entity.data as any)?.contract?.printed !== undefined).length,
          selfChanges: [...self.keys()],
          a: Object.fromEntries(a),
          b: Object.fromEntries(b),
          upgrade: Object.fromEntries(upgrade),
          downgrade: Object.fromEntries(downgrade),
        })
      } else {
        results.push({pkg, stride, commit, selfChanges: [...self.keys()], first: true})
      }
    } catch (error) {
      results.push({pkg, stride, commit, compareError: String(error instanceof Error ? error.message : error).slice(0, 300)})
    }
    writeFileSync(out, JSON.stringify(results))
    process.stderr.write(`${pkg} ${commit.slice(0, 9)} done\n`)
    previous = current
    previousCommit = commit
  }
}
writeFileSync(out, JSON.stringify(results, null, 1))
rmSync(scratch, {recursive: true, force: true})
