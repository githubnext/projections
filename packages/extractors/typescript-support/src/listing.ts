import {launchFileSync} from './launch.ts'
import {lstat, readdir, realpath} from 'node:fs/promises'
import path from 'node:path'
import {MAX_INPUT_FILES, MAX_LISTING_BYTES} from './constants.js'

/** `PROJECTIONS_GIT`'s value when the bridge found no Git outside the repository. */
const NO_GIT = '-'

/** What listing a checkout fails with when the bridge found no Git. */
const GIT_NEEDED = 'git is needed on PATH, outside the repository: install Git'

/** Why the helper starts Git, as the record of the programs it started says it. */
const GIT_PURPOSE = 'Listing the revision with Git'

/** Orders paths by their UTF-16 code units, whatever the locale. */
function byCodeUnits(a: string, b: string): number {
  if (a < b) return -1
  if (a > b) return 1
  return 0
}

function bounded(files: string[]): string[] {
  if (files.length > MAX_INPUT_FILES) throw new Error(`Extractor input exceeds ${MAX_INPUT_FILES} files`)
  return files
}

/**
 * The Git to start: the one `PROJECTIONS_GIT` names, the absolute path of the Git the bridge found outside the
 * repository, so no lookup by name (Windows' searches the working directory, the project's, first) chooses it; else
 * `git` on `PATH`. When it is `-`, the bridge found no Git outside the repository, and this throws rather than run one
 * by name.
 */
export function gitProgram(): string {
  const named = process.env.PROJECTIONS_GIT
  if (named === NO_GIT) throw new Error(GIT_NEEDED)
  else if (named === undefined || named === '') return 'git'
  else return named
}

/**
 * Runs Git in `cwd` without hooks, prompts, locks or a file-system monitor; `stderr` says where its errors go. It starts
 * through the SDK's `launchFileSync`, which records it.
 */
function git(cwd: string, args: string[], stderr: 'inherit' | 'ignore' = 'inherit'): Buffer {
  return launchFileSync(gitProgram(), ['-c', 'core.fsmonitor=false', '-c', 'core.hooksPath=/dev/null', ...args], {
    purpose: GIT_PURPOSE,
    cwd,
    maxBuffer: MAX_LISTING_BYTES,
    stdio: ['ignore', 'pipe', stderr],
    env: {...process.env, GIT_CONFIG_NOSYSTEM: '1', GIT_OPTIONAL_LOCKS: '0', GIT_TERMINAL_PROMPT: '0'},
  })
}

/** Whether a `.git` (a directory, or a worktree's or submodule's file) is at or above `directory`. */
async function underGit(directory: string): Promise<boolean> {
  const found = async (current: string): Promise<boolean> =>
    lstat(path.join(current, '.git')).then(
      () => true,
      () => false,
    )
  for (let current = path.resolve(directory); ; current = path.dirname(current)) {
    if (await found(current)) return true
    else if (path.dirname(current) === current) return false
  }
}

/**
 * Whether `top` is the top of a Git working tree: a checkout read in place. A
 * materialized revision is a plain directory, which isn't, so its files are walked.
 * When the bridge found no Git and a `.git` is at or above `top`, this throws
 * rather than walk a checkout's ignored files as if they were the revision's.
 */
async function isCheckout(top: string): Promise<boolean> {
  let toplevel: string
  try {
    // Only Git's terminating newline: a directory's name may itself end in white space.
    toplevel = git(top, ['rev-parse', '--show-toplevel'], 'ignore').toString('utf8').replace(/\n$/u, '')
  } catch (error) {
    if (process.env.PROJECTIONS_GIT === NO_GIT && (await underGit(top))) throw error
    return false
  }
  return (await realpath(toplevel)) === (await realpath(top))
}

/**
 * The files of a plain directory, a materialized revision, which has no ignored
 * files. Installed packages (`node_modules`, which the compiler reads on
 * demand) and build caches tagged with `CACHEDIR.TAG` (Cargo's `target`) are
 * still skipped, since they are never program sources.
 */
async function walked(root: string, prefix = '', result: string[] = []): Promise<string[]> {
  const entries = (await readdir(path.join(root, prefix), {withFileTypes: true})).toSorted((a, b) => byCodeUnits(a.name, b.name))
  if (prefix && entries.some(entry => entry.name === 'CACHEDIR.TAG' && entry.isFile())) return result
  for (const entry of entries) {
    if (entry.name === '.git' || (entry.name === 'node_modules' && entry.isDirectory())) continue
    const relative = prefix ? `${prefix}/${entry.name}` : entry.name
    if (entry.isDirectory()) await walked(root, relative, result)
    else result.push(relative)
    bounded(result)
  }
  return result
}

/**
 * The files of a checkout under `root`: what Git lists there, tracked files and
 * untracked ones it doesn't ignore, so installed packages and build output are
 * never sources.
 */
async function listed(root: string): Promise<string[]> {
  const output = git(root, ['ls-files', '-z', '--cached', '--others', '--exclude-standard'])
  const result: string[] = []
  for (const name of new Set(output.toString('utf8').split('\0'))) {
    if (!name || name.endsWith('/')) continue
    const entry = await lstat(path.join(root, name)).catch(() => undefined)
    if (entry && (entry.isFile() || entry.isSymbolicLink())) result.push(name)
  }
  return bounded(result).toSorted(byCodeUnits)
}

/**
 * The revision's files under `root` (the project's directory in the repository
 * at `top`), relative to `root`. A working tree read in place or a workspace is
 * listed by Git. So is a repository root that is a Git checkout, whatever its
 * request's mode says, so its ignored files (build output such as Cargo's
 * `target`, or installed packages) are never counted.
 */
export async function revisionFiles(top: string, root: string, mode: string): Promise<string[]> {
  if (mode !== 'materialized' || (await isCheckout(top))) return listed(root)
  return walked(root)
}
