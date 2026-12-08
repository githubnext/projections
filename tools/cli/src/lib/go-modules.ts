// The Go modules in the package map: each go.mod under packages/ that isn't inside a workspace, a crate or another
// module.
import {existsSync} from 'node:fs'
import {join} from 'node:path'
import {git} from './repo.ts'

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
