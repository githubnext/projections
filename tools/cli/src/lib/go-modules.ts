// The Go modules in the package map: each go.mod under packages/ that isn't inside a workspace, a crate or another
// module; and the `go` gate.
import {spawnSync} from 'node:child_process'
import {existsSync} from 'node:fs'
import {join} from 'node:path'
import {goToolOutputBytes} from '../constants.ts'
import type {GateContext, Plan} from './gates.ts'
import {TOOLS} from './invocation.ts'
import {parseProblems, type Problem} from './problems.ts'
import {git, onPath, posix} from './repo.ts'

/**
 * Directories of the Go modules under packages/ that Git tracks or would add: a go.mod in a directory that isn't in
 * another module or one of `inside` (the npm workspaces and crates), so a crate's Go helper and test fixtures aren't
 * units of their own.
 */
export function goModules(root: string, inside: readonly string[]): string[] {
  const listed = git(root, [
    '-c',
    'core.fsmonitor=false',
    'ls-files',
    '--cached',
    '--others',
    '--exclude-standard',
    '--',
    'packages/**/go.mod',
  ])
  const directories = (listed ?? '')
    .split('\n')
    .filter(path => path.endsWith('/go.mod') && existsSync(join(root, path)))
    .map(path => path.slice(0, -'/go.mod'.length))
  const within = (path: string, parents: readonly string[]) => parents.some(parent => path.startsWith(`${parent}/`))
  return [...new Set(directories)].filter(path => !within(path, inside) && !within(path, directories)).toSorted()
}

/** The `module` path a go.mod declares. */
export function goModulePath(text: string): string | undefined {
  return /^module\s+"?([^\s"]+)"?\s*$/mu.exec(text)?.[1]
}

/** The Go modules to check: every one, or those the change touches. */
const checkedModules = (context: GateContext) =>
  context.units.filter(unit => unit.kinds.includes('go') && (!context.affected || context.affected.changed.includes(unit.path)))

/** gofmt and go vet over each Go module, as problems; without Go, a problem in CI and a skip elsewhere. */
export function goPlan(context: GateContext): Plan {
  const modules = checkedModules(context)
  if (!modules.length) return {skip: context.affected ? 'no Go module changed' : 'no Go module'}
  if (!onPath('go')) {
    if (!process.env.CI) return {skip: 'needs Go (https://go.dev/dl/)'}
    return {internal: () => [{file: undefined, line: undefined, message: 'Go is not installed, so the Go modules went unchecked'}]}
  }
  return {
    internal: () =>
      modules.flatMap(unit => {
        const options = {cwd: join(context.root, unit.path), encoding: 'utf8', maxBuffer: goToolOutputBytes} as const
        const unformatted = spawnSync('gofmt', ['-l', '.'], options)
        const vet = spawnSync('go', ['vet', './...'], options)
        const failed = (tool: string, ran: typeof vet): Problem[] => {
          if (ran.status === 0) return []
          const output = ran.error ? ran.error.message : ran.stderr
          const problems = parseProblems(output, context.root, unit.path)
          if (problems.length) return problems
          else return [{file: unit.path, line: undefined, message: `${tool} failed: ${output.trim()}`}]
        }
        return [
          ...unformatted.stdout
            .split('\n')
            .filter(Boolean)
            .map(file => ({
              file: `${unit.path}/${posix(file)}`,
              line: 1,
              message: `not formatted as gofmt formats it (${TOOLS} fix --only gofmt)`,
            })),
          ...failed('gofmt', unformatted),
          ...failed('go vet', vet),
        ]
      }),
  }
}
