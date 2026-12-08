// `visual-diff`: the built-in renderers drawn at a base revision and at this checkout, then compared byte for byte, so a
// change meant to look the same (a refactor, a moved constant) can show that nothing it draws changed.
import {existsSync, readFileSync, writeFileSync} from 'node:fs'
import {join, relative} from 'node:path'
import {pathToFileURL} from 'node:url'
import {Cli, z} from 'incur'
import {TOOLS} from '../lib/gates.ts'
import {resolveBase} from '../lib/git.ts'
import {loadUnits} from '../lib/packages.ts'
import {git, run, type Command} from '../lib/repo.ts'
import {tail} from '../lib/problems.ts'
import {failureTailLines, shortCommitLength} from '../constants.ts'
import {buildReport} from './work/build.ts'
import {UsageError} from './work/change-set.ts'
import {guard, next, progress as reporter, settle} from '../outcome.ts'

export interface VisualDiffOptions {
  /** The revision to compare with: a ref, or the merge base with the upstream or default branch. */
  base?: string | undefined
  /** Only scenarios whose key (`<renderer>/<scenario>`) contains this. */
  filter?: string | undefined
  /** Pages drawing at once. */
  workers?: number | undefined
  /** Build what is out of date first, here and in the base's worktree (`false` draws what is built). */
  build?: boolean | undefined
  /** Draw the scenarios too large for every frame (`graph/large-workspace`). */
  stress?: boolean | undefined
}

export interface ChangedFrame {
  path: string
  /** Pixels that differ, on the larger of each side when the sizes differ. */
  pixels: number
  /** `base → head` sizes, when they differ. */
  size?: string
}

interface Comparison {
  frames: number
  /** Frames both sides drew, by scenario. */
  perScenario: Record<string, number>
  unchanged: number
  changed: ChangedFrame[]
  /** Frames whose bytes differ only by the raster's noise, a level or two in a channel: counted as unchanged. */
  noisy: string[]
  added: string[]
  removed: string[]
  problems: string[]
  diffs?: string
}

/** Where everything is kept between runs, under the ignored `.data/`. */
const directory = '.data/visual-diff'
const script = 'packages/renderers/harness/scripts/visual.mjs'
/** What drawing a scenario needs built, besides each renderer: the CLI (which serves the Inspector) and the stage helpers. */
const drawing = ['packages/cli', 'packages/renderers/testing']

/** The renderer packages a scenarios file presents: each `packages/renderers/*` workspace with a `scenarios.json`. */
export function rendererWorkspaces(root: string): string[] {
  return loadUnits(root)
    .filter(unit => unit.kinds.includes('npm') && unit.path.startsWith('packages/renderers/'))
    .filter(unit => existsSync(join(root, unit.path, 'scenarios.json')))
    .map(unit => unit.path)
    .toSorted()
}

/** The last line of a command's output that is a JSON object: the visual script's result. */
export function lastJson(output: string): unknown {
  const line = output
    .split('\n')
    .map(text => text.trim())
    .findLast(text => text.startsWith('{') && text.endsWith('}'))
  return line ? JSON.parse(line) : undefined
}

const isComparison = (value: unknown): value is Comparison =>
  typeof value === 'object' &&
  value !== null &&
  'perScenario' in value &&
  ['changed', 'noisy', 'added', 'removed', 'problems'].every(key => key in value && Array.isArray(Reflect.get(value, key)))

/** The scenario (`<renderer>/<scenario>`) a frame path or problem names. */
export function scenarioOf(text: string): string | undefined {
  return /^(?:(?:base|head): )?([^/\s]+\/[^/\s]+)/u.exec(text)?.[1]
}

/** The scenarios with a frame that changed, came or went, or failed to draw. */
export function flaggedScenarios(result: Comparison): string[] {
  const texts = [...result.changed.map(frame => frame.path), ...result.added, ...result.removed, ...result.problems]
  return [...new Set(texts.flatMap(text => scenarioOf(text) ?? []))].toSorted()
}

/** The first pass's result with every rechecked scenario's frames as the second pass drew them. */
export function mergeRecheck(first: Comparison, again: Comparison, keys: readonly string[]): Comparison {
  const outside = (text: string) => !keys.includes(scenarioOf(text) ?? '')
  const changed = [...first.changed.filter(frame => outside(frame.path)), ...again.changed]
  const perScenario = {
    ...Object.fromEntries(Object.entries(first.perScenario).filter(([key]) => !keys.includes(key))),
    ...again.perScenario,
  }
  const frames = Object.values(perScenario).reduce((sum, count) => sum + count, 0)
  return {
    frames,
    perScenario,
    unchanged: frames - changed.length,
    changed,
    noisy: [...first.noisy.filter(outside), ...again.noisy],
    added: [...first.added.filter(outside), ...again.added],
    removed: [...first.removed.filter(outside), ...again.removed],
    problems: [...first.problems.filter(outside), ...again.problems],
    ...(again.diffs ? {diffs: again.diffs} : {}),
  }
}

async function step(root: string, command: Command, what: string, progress?: (line: string) => void) {
  progress?.(`▸ ${what}`)
  const ran = await run(root, command, {echo: progress !== undefined})
  if (ran.exitCode !== 0) throw new Error(`${what} failed (${ran.command}):\n${tail(ran.output, failureTailLines).join('\n')}`)
  return ran
}

/**
 * Builds what is out of date of each target with the base's own build planning, in a process of its own: `tools build`
 * always rebuilds the target it is asked for, and a warm base needs nothing rebuilt. Arguments: the planner's module
 * URL, the base's root, then the targets.
 */
const staleBuild = `
const [planner, root, ...targets] = process.argv.slice(1)
const {buildReport} = await import(planner)
for (const target of targets) {
  const report = await buildReport(root, {target, stale: true})
  if (report.status === 'fail') throw new Error('Building ' + target + ' failed: npm run tools -- build ' + target + ' says why')
}
`

/**
 * A worktree of `commit` under `.data/visual-diff/base`, its dependencies installed when its lockfile changed since the
 * last run, and its renderers built: what the base draws.
 */
async function baseWorktree(root: string, commit: string, build: boolean, progress?: (line: string) => void): Promise<string> {
  const worktree = join(root, directory, 'base')
  if (existsSync(join(worktree, '.git'))) {
    await step(
      root,
      {argv: ['git', '-C', worktree, 'checkout', '--quiet', '--force', '--detach', commit]},
      `base worktree at ${commit.slice(0, shortCommitLength)}`,
      progress,
    )
  } else {
    await step(
      root,
      {argv: ['git', 'worktree', 'add', '--force', '--detach', worktree, commit]},
      `base worktree at ${commit.slice(0, shortCommitLength)}`,
      progress,
    )
  }
  const lock = readFileSync(join(worktree, 'package-lock.json'), 'utf8')
  const installed = join(root, directory, 'base-installed.json')
  if (!existsSync(join(worktree, 'node_modules')) || !existsSync(installed) || readFileSync(installed, 'utf8') !== lock) {
    await step(root, {argv: ['npm', 'ci', '--no-audit', '--no-fund'], cwd: worktree}, 'npm ci in the base worktree', progress)
    writeFileSync(installed, lock)
  }
  if (build) {
    const planner = pathToFileURL(join(worktree, 'tools/cli/src/commands/work/build.ts')).href
    const argv = ['node', '--input-type=module', '-e', staleBuild, planner, worktree, ...rendererWorkspaces(worktree)]
    await step(root, {argv, cwd: worktree}, 'build the base renderers that are out of date', progress)
  }
  return worktree
}

async function buildHere(root: string, progress?: (line: string) => void) {
  for (const target of [...drawing, ...rendererWorkspaces(root)]) {
    const report = await buildReport(root, {target, stale: true}, progress)
    if (report.status === 'fail') {
      const failed = report.steps.find(item => item.status === 'failed')
      throw new Error(`Building ${target} failed at ${failed?.workspace ?? target}; ${TOOLS} build ${target} says why`)
    }
  }
}

/** Which scenarios a capture draws: exactly `keys` when given (a recheck), else those `filter` matches, else all. */
function scenarioArguments(options: {keys?: readonly string[]; filter?: string | undefined}): string[] {
  if (options.keys) return ['--keys', options.keys.join(',')]
  return options.filter ? ['--filter', options.filter] : []
}

async function captureFrames(
  root: string,
  out: string,
  renderers: string,
  options: VisualDiffOptions & {keys?: readonly string[]},
  what: string,
  progress?: (line: string) => void,
) {
  const argv = [
    'node',
    script,
    'capture',
    '--out',
    out,
    '--renderers',
    renderers,
    ...scenarioArguments(options),
    ...(options.workers !== undefined ? ['--workers', String(options.workers)] : []),
    ...(options.stress ? ['--stress'] : []),
  ]
  await step(root, {argv}, what, progress)
}

/** What to look at next: changed frames' diff images, else frames only one side drew, else a scenario that failed, else the gates. */
function nextSteps(root: string, result: Comparison, diffs: string, frames: string): string[] {
  if (result.changed.length) return [`Open ${relative(root, diffs)}: each changed frame, its changed pixels in magenta`]
  if (result.added.length + result.removed.length) {
    return [`Open ${relative(root, frames)}: base/ and head/ hold the frames only one side drew (added, removed)`]
  }
  if (result.problems.length) return [`${TOOLS} visual-diff --filter <renderer>/<scenario>: draw a scenario a problem names on its own`]
  return [`${TOOLS} check --affected`]
}

export async function visualDiffReport(root: string, options: VisualDiffOptions, progress?: (line: string) => void) {
  const base = resolveBase(root, options.base)
  if (!base) throw new UsageError(`No revision ${options.base ?? 'to compare with'}`, 'Pass --base <ref>, such as origin/main')
  const head = git(root, ['rev-parse', 'HEAD']) ?? 'HEAD'
  const build = options.build ?? true
  if (build) await buildHere(root, progress)
  const worktree = await baseWorktree(root, base.commit, build, progress)
  // Both sides are drawn by this checkout's CLI, Inspector and script, each serving its own bundles as the built-in
  // renderers: only the renderers and their scenarios differ.
  const draw = async (pass: string, keys?: readonly string[]) => {
    const frames = {base: join(root, directory, pass, 'base'), head: join(root, directory, pass, 'head')}
    const diffs = join(root, directory, pass, 'diffs')
    const scope = {...options, ...(keys ? {keys} : {})}
    await captureFrames(root, frames.base, join(worktree, 'packages/renderers'), scope, `draw the base (${base.ref})`, progress)
    await captureFrames(root, frames.head, join(root, 'packages/renderers'), scope, 'draw this checkout', progress)
    const compared = await step(root, {argv: ['node', script, 'compare', frames.base, frames.head, '--out', diffs]}, 'compare', progress)
    const result = lastJson(compared.output)
    if (!isComparison(result)) throw new Error(`The comparison printed no result:\n${tail(compared.output, failureTailLines).join('\n')}`)
    return result
  }
  const first = await draw('frames')
  // A scenario that drew anything differently, or failed to draw, is drawn again on both sides: a frame that came out
  // differently once (a stage that settled a few pixels taller, a page that timed out) isn't reported unless it does so
  // again.
  const keys = flaggedScenarios(first)
  const again = keys.length ? await draw('recheck', keys) : undefined
  const result = again ? mergeRecheck(first, again, keys) : first
  const diffs = join(root, directory, again ? 'recheck' : 'frames', 'diffs')
  if (result.frames + result.added.length + result.removed.length + result.problems.length === 0) {
    throw new UsageError(
      `Nothing was drawn${options.filter ? `: no scenario key contains ${options.filter}` : ''}`,
      'Keys are <renderer>/<scenario>, as in packages/renderers/<renderer>/scenarios.json',
    )
  }
  const differs = result.changed.length + result.added.length + result.removed.length > 0
  return {
    status: differs || result.problems.length ? ('fail' as const) : ('pass' as const),
    base: {ref: base.ref, commit: base.commit, reason: options.base ? '--base' : base.reason},
    head,
    frames: result.frames,
    unchanged: result.unchanged,
    changed: result.changed,
    noisy: result.noisy,
    added: result.added,
    removed: result.removed,
    problems: result.problems,
    ...(result.diffs ? {diffs: result.diffs} : {}),
    rechecked: keys,
    framesDirectory: relative(root, join(root, directory, 'frames')),
    next: nextSteps(root, result, diffs, join(root, directory, again ? 'recheck' : 'frames')),
  }
}

export function visualDiffCommand(root: string) {
  return Cli.command({
    description:
      'Draw every built-in renderer scenario at a base revision and at this checkout (each comparison mode, 1280 and 390 px, light and dark) and compare the PNGs byte for byte: a change meant to look the same shows that it does',
    hint: [
      "Both sides are drawn by this checkout's CLI and Inspector, so only the renderers, the kit and the scenarios differ.",
      'The base is checked out and built in .data/visual-diff/base; frames and diff images (changed pixels in magenta) are kept in .data/visual-diff.',
      'A scenario that draws anything differently, or fails to draw, is drawn again on both sides, and only what differs again is reported (rechecked lists them).',
      'Heavy: a browser draws thousands of frames. Exits 1 when any frame differs.',
    ].join(' '),
    options: z.object({
      base: z.string().optional().describe('Compare with this ref instead of the merge base with the upstream or default branch'),
      filter: z.string().optional().describe('Only scenarios whose key (<renderer>/<scenario>) contains this'),
      workers: z.number().default(2).describe('Pages drawing at once'),
      build: z.boolean().default(true).describe('Build what is out of date first, here and in the base (--no-build draws what is built)'),
      stress: z.boolean().default(false).describe('Also draw the scenarios too large for every frame (graph/large-workspace)'),
    }),
    examples: [
      {options: {}, description: 'This change against its merge base'},
      {options: {base: 'origin/main', filter: 'database/'}, description: "One renderer's scenarios against main"},
    ],
    output: z.object({
      status: z.enum(['pass', 'fail']),
      base: z.object({ref: z.string(), commit: z.string(), reason: z.string()}),
      head: z.string(),
      frames: z.number().describe('Frames both sides drew'),
      unchanged: z.number(),
      changed: z.array(z.object({path: z.string(), pixels: z.number(), size: z.string().optional()})),
      noisy: z.array(z.string()).describe('Frames that differ only by a level or two of raster noise; counted as unchanged'),
      rechecked: z.array(z.string()).describe('Scenarios drawn again after drawing differently or failing the first time'),
      added: z.array(z.string()).describe('Frames only this checkout drew'),
      removed: z.array(z.string()).describe('Frames only the base drew'),
      problems: z.array(z.string()).describe('Frames that failed to draw or never held still'),
      diffs: z.string().optional().describe('Directory of diff images'),
      framesDirectory: z.string(),
      next,
    }),
    run: c => guard(async () => settle(await visualDiffReport(root, c.options, reporter(c.agent)))),
  })
}
