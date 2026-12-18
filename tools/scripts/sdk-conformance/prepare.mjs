// How the conformance runner (../sdk-conformance.mjs) readies a case for a driver: what its family needs on disk (a
// revision, a Git repository, a generation store, a tree with symlinks) under a fresh temporary directory, with the
// paths the case names filled in, and the tool a processes case runs.
import {spawnSync} from 'node:child_process'
import {mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'

/** `value` with every string that is `from`, or a path under it, moved under `to`. */
function moved(value, from, to) {
  if (typeof value === 'string') return value === from || value.startsWith(`${from}/`) ? `${to}${value.slice(from.length)}` : value
  if (Array.isArray(value)) return value.map(item => moved(item, from, to))
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, moved(item, from, to)]))
  }
  return value
}

/** A fresh, real temporary directory: what the case's paths are under, and its cleanup. */
function temporary() {
  const directory = realpathSync(mkdtempSync(join(tmpdir(), 'projections-conformance-')))
  return {directory, cleanup: () => rmSync(directory, {recursive: true, force: true})}
}

/** Writes each of `names`, empty, under `directory`. */
function written(directory, names = []) {
  for (const name of names) {
    mkdirSync(join(directory, name, '..'), {recursive: true})
    writeFileSync(join(directory, name), '')
  }
}

/** Runs Git in `directory`, quietly and without the user's configuration: what it writes. */
function git(directory, ...args) {
  const ran = spawnSync('git', ['-c', 'user.name=conformance', '-c', 'user.email=conformance@example.com', ...args], {
    cwd: directory,
    encoding: 'utf8',
    env: {...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1'},
  })
  if (ran.status !== 0) throw new Error(`git ${args.join(' ')} failed: ${ran.stderr || ran.error}`)
  return ran.stdout.trim()
}

/**
 * A protocol case ready for a driver: its revision, a fresh directory holding its `files`, in place of the root its
 * request names, in the request and in what it expects, so an SDK that opens the revision when it reads the request
 * opens a real one.
 */
function preparedProtocol(testCase) {
  const {directory, cleanup} = temporary()
  written(directory, testCase.files)
  const named = testCase.stdin.repository.root
  const stdin =
    named === undefined
      ? testCase.stdin
      : {...testCase.stdin, repository: {...moved(testCase.stdin.repository, named, directory), root: directory}}
  const outcomes = Object.fromEntries(['expected', 'report'].filter(key => testCase[key] !== undefined).map(key => [key, testCase[key]]))
  const expected = named === undefined ? outcomes : moved(outcomes, named, directory)
  return {testCase: {...testCase, stdin, ...expected}, cleanup}
}

/** The request a files case's revision makes, for a driver to read and list. */
const filesRequest = repository => ({
  protocolVersion: 0,
  projection: {id: 'conformance', definition: {id: 'conformance'}},
  repository: {...repository, revision: {kind: 'commit', ref: 'HEAD', commit: '0123456789abcdef0123456789abcdef01234567', dirty: false}},
  capabilities: {trusted: true, network: false},
})

/**
 * A files case ready for a driver: its revision on disk (the case's `files` under a fresh root, its listing in a file
 * beside it, and for `git`, a repository with `tracked` committed, then `untracked` and the `ignored` files with a
 * `.gitignore` naming them), or, in `git-objects` mode, only the Git directory and the commit's tree; the request
 * that names it, and `{listing}` in its expected message filled.
 */
function preparedFiles(testCase) {
  const {directory, cleanup} = temporary()
  const revision = join(directory, 'revision')
  mkdirSync(revision)
  const repository = {...testCase.repository, root: revision}
  written(revision, testCase.files)
  if (testCase.git) {
    git(revision, 'init', '-q')
    // The SDKs list a checkout with git ls-files, which would read the user's own excludes: none, so only the case's.
    writeFileSync(join(directory, 'excludes'), '')
    git(revision, 'config', 'core.excludesFile', join(directory, 'excludes'))
    written(revision, testCase.git.tracked)
    git(revision, 'add', '-A')
    git(revision, 'commit', '-q', '-m', 'conformance')
    for (const name of testCase.git.deleted ?? []) rmSync(join(revision, name))
    written(revision, [...(testCase.git.untracked ?? []), ...(testCase.git.ignored ?? [])])
    if (testCase.git.ignored) writeFileSync(join(revision, '.gitignore'), `${testCase.git.ignored.join('\n')}\n`)
  }
  if (repository.mode === 'git-objects') {
    delete repository.root
    repository.git = {directory: join(revision, '.git'), tree: git(revision, 'rev-parse', 'HEAD^{tree}')}
  }
  const listing = join(directory, 'files.json')
  if (testCase.listing || testCase.listingText) {
    writeFileSync(listing, testCase.listingText ?? JSON.stringify(testCase.listing))
    repository.files = {file: listing}
  }
  const error = testCase.error?.replaceAll('{listing}', listing)
  return {testCase: {...testCase, request: filesRequest(repository), ...(error ? {error} : {})}, cleanup}
}

/** A generations case ready for a driver: its `store` written as a snapshot the request names. */
function preparedGenerations(testCase) {
  const {directory, cleanup} = temporary()
  const file = join(directory, 'generations.jsonl')
  writeFileSync(file, `${testCase.store.join('\n')}\n`)
  return {testCase: {...testCase, request: {generations: {file}}}, cleanup}
}

/** A paths case ready for a driver: its `tree` under a fresh root the case names. */
function preparedPaths(testCase) {
  const {directory, cleanup} = temporary()
  written(directory, testCase.tree.files)
  for (const [name, target] of Object.entries(testCase.tree.symlinks ?? {})) symlinkSync(target, join(directory, name))
  return {testCase: {...testCase, root: directory}, cleanup}
}

/** A processes case's text, as bytes: a string or `{repeat, times}` in UTF-8, `{hex}` raw, or an array of them joined. */
function bytes(given) {
  if (given === undefined) return Buffer.alloc(0)
  if (typeof given === 'string') return Buffer.from(given, 'utf8')
  if (Array.isArray(given)) return Buffer.concat(given.map(bytes))
  if (given.hex !== undefined) return Buffer.from(given.hex, 'hex')
  return Buffer.from(given.repeat.repeat(given.times), 'utf8')
}

/**
 * The tool a processes case runs: this Node with a script, in `directory`, writing what the case says (a file, since
 * its output can be longer than Windows allows a command line), or one that doesn't exist.
 */
function tool(given, directory) {
  if (given === 'missing') return [join(directory, 'missing-tool')]
  const writes = {stdout: bytes(given.stdout).toString('base64'), stderr: bytes(given.stderr).toString('base64'), exit: given.exit ?? 0}
  const script = join(directory, 'tool.cjs')
  writeFileSync(
    script,
    `const t = ${JSON.stringify(writes)}
process.stdout.write(Buffer.from(t.stdout, 'base64'))
process.stderr.write(Buffer.from(t.stderr, 'base64'))
process.exitCode = t.exit
`,
  )
  return [process.execPath, script]
}

/** A processes case ready for a driver: its tool's argv, its expected texts written out and `{tool}` filled. */
function preparedProcesses(testCase) {
  const {directory, cleanup} = temporary()
  const argv = tool(testCase.tool, directory)
  const expected =
    testCase.expected && Object.fromEntries(Object.entries(testCase.expected).map(([key, value]) => [key, bytes(value).toString('utf8')]))
  const error = testCase.error?.replaceAll('{tool}', argv[0])
  return {testCase: {...testCase, argv, ...(expected ? {expected} : {}), ...(error ? {error} : {})}, cleanup}
}

/** A case ready for a driver: with what its family needs on disk, and how to remove it. */
export function prepared(family, testCase) {
  if (family === 'protocol' && testCase.stdin?.repository) return preparedProtocol(testCase)
  if (family === 'paths' && testCase.tree) return preparedPaths(testCase)
  if (family === 'processes') return preparedProcesses(testCase)
  if (family === 'files') return preparedFiles(testCase)
  if (family === 'generations' && testCase.store) return preparedGenerations(testCase)
  return {testCase}
}
