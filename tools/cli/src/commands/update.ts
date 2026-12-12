// `update`: brings vendored third-party code up to date from upstream. Unlike `fix` it needs the network, so it only
// runs when asked. The work is done by the owning workspace's script, run with --json and reported here.
import {existsSync} from 'node:fs'
import {join} from 'node:path'
import {TOOLS} from '../lib/gates.ts'
import {type Problem, tail} from '../lib/problems.ts'
import {display, run, type Command} from '../lib/repo.ts'
import {PrerequisiteError} from './install.ts'
import {UsageError} from './work/change-set.ts'
import {registryCommitLength} from '../constants.ts'
import {arrayOf, either, isBoolean, isNumber, isString, oneOf, optional, shape, type Guard} from '../lib/guards.ts'

export const SHADCN_SCRIPT = 'packages/host/core/scripts/shadcn/update.mjs'
const COMPONENTS = 'packages/host/core/src/ui/components'

export interface ShadcnOptions {
  components?: readonly string[] | undefined
  check?: boolean | undefined
  dryRun?: boolean | undefined
  version?: string | undefined
  unreleased?: boolean | undefined
}

interface ComponentResult {
  name: string
  status: string
  conflicts?: number
  line?: number
}

type ScriptResult =
  | {
      status: 'pass' | 'fail'
      mode: 'check' | 'dry-run' | 'update'
      style: string
      ours: string
      upstream: string
      registry: {repository: string; head: string; moved: {sha: string; message: string; path: string}[]}
      components: ComponentResult[]
      written: boolean
    }
  | {error: {kind: 'usage' | 'prerequisite'; message: string; hint?: string}}

/** The update script's result line: a summary of what it did, or the error that stopped it. */
const isScriptResult: Guard<ScriptResult> = either(
  shape({
    status: oneOf('pass', 'fail'),
    mode: oneOf('check', 'dry-run', 'update'),
    style: isString,
    ours: isString,
    upstream: isString,
    registry: shape({
      repository: isString,
      head: isString,
      moved: arrayOf(shape({sha: isString, message: isString, path: isString})),
    }),
    components: arrayOf(shape({name: isString, status: isString, conflicts: optional(isNumber), line: optional(isNumber)})),
    written: isBoolean,
  }),
  shape({error: shape({kind: oneOf('usage', 'prerequisite'), message: isString, hint: optional(isString)})}),
)

export function shadcnCommand(options: ShadcnOptions): Command {
  return {
    argv: [
      'node',
      SHADCN_SCRIPT,
      '--json',
      ...(options.check ? ['--check'] : []),
      ...(options.dryRun ? ['--dry-run'] : []),
      ...(options.version ? ['--version', options.version] : []),
      ...(options.unreleased ? ['--unreleased'] : []),
      ...(options.components ?? []),
    ],
  }
}

/** The script's one JSON line: the last line of its output that parses as a result. */
export function parseScriptResult(output: string): ScriptResult | undefined {
  for (const line of output.trimEnd().split('\n').toReversed()) {
    if (!line.startsWith('{')) continue
    try {
      const parsed: unknown = JSON.parse(line)
      if (isScriptResult(parsed)) return parsed
    } catch {
      continue
    }
  }
  return undefined
}

/** The same request again, with `flags` in place of --check and --dry-run. */
function again(options: ShadcnOptions, ...flags: string[]): string {
  return [
    `${TOOLS} update shadcn`,
    ...flags,
    ...(options.version ? ['--version', options.version] : []),
    ...(options.unreleased ? ['--unreleased'] : []),
    ...(options.components ?? []),
  ].join(' ')
}

/**
 * What to do after updating the shadcn components: a check that found changes previews and applies them, a preview
 * applies them, and an update resolves its conflicts, then reviews and tests what it changed.
 */
function shadcnNext(
  mode: Exclude<ScriptResult, {error: unknown}>['mode'],
  changed: boolean,
  problems: Problem[],
  options: ShadcnOptions,
): string[] {
  if (mode === 'check') return changed ? [again(options, '--dry-run'), again(options)] : []
  if (mode === 'dry-run') return changed ? [again(options)] : []
  return [
    ...(problems.length ? [`Resolve the conflicts in ${problems.map(problem => problem.file).join(', ')}`] : []),
    'git diff --stat',
    `${TOOLS} test host`,
    `${TOOLS} check --affected`,
  ]
}

export function shadcnSummary(result: Exclude<ScriptResult, {error: unknown}>, options: ShadcnOptions) {
  const file = (name: string) => `${COMPONENTS}/${name}.tsx`
  const problems: Problem[] = []
  for (const component of result.components) {
    if (component.status === 'changed') {
      problems.push({file: file(component.name), line: undefined, message: `changed upstream since ${result.ours}`})
    }
    if (component.status === 'conflict') {
      problems.push({
        file: file(component.name),
        line: result.written ? component.line : undefined,
        message: `${component.conflicts} conflict(s) merging ${result.upstream}: ${
          result.written ? 'resolve the diff3 markers (ours, base, upstream)' : 'an update would leave diff3 markers'
        }`,
      })
    }
  }
  const changed = result.components.some(component => component.status !== 'unchanged')
  const next = shadcnNext(result.mode, changed, problems, options)
  return {
    status: result.status,
    mode: result.mode,
    ours: result.ours,
    upstream: result.upstream,
    registry: `${result.registry.repository} main@${result.registry.head.slice(0, registryCommitLength)}`,
    ...(result.registry.moved.length
      ? {
          moved: result.registry.moved.map(change => ({
            sha: change.sha.slice(0, registryCommitLength),
            message: change.message,
            path: change.path,
          })),
        }
      : {}),
    components: result.components.map(({name, status, conflicts}) => ({
      name,
      status,
      ...(conflicts !== undefined && conflicts !== 0 ? {conflicts} : {}),
    })),
    written: result.written,
    problems,
    next,
  }
}

export async function shadcnReport(root: string, options: ShadcnOptions, progress?: (line: string) => void) {
  if (options.check && options.dryRun) throw new UsageError('Pass --check or --dry-run, not both')
  if (!existsSync(join(root, SHADCN_SCRIPT))) throw new PrerequisiteError(`${SHADCN_SCRIPT} is missing`, 'Run it in a Projections checkout')
  const command = shadcnCommand(options)
  progress?.(`  $ ${display(command)}`)
  const ran = await run(root, command)
  const result = parseScriptResult(ran.output)
  if (!result) throw new Error(`${SHADCN_SCRIPT} exited ${ran.exitCode} without a result:\n${tail(ran.output).join('\n')}`)
  if ('error' in result) {
    const {kind, message, hint} = result.error
    throw kind === 'usage' ? new UsageError(message, hint) : new PrerequisiteError(message, hint)
  }
  return shadcnSummary(result, options)
}
