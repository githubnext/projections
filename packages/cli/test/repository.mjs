import {execFileSync} from 'node:child_process'
import {appendFile, copyFile, cp, mkdir, mkdtemp, rm} from 'node:fs/promises'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {after} from 'node:test'
import {fileURLToPath} from 'node:url'

const examples = fileURLToPath(new URL('../../../examples/polyglot/', import.meta.url))
/** This workspace's Prisma, whose schema engine prisma-schema reads a Prisma 5–7 schema with. */
const prisma = fileURLToPath(new URL('../../../node_modules/prisma/', import.meta.url))

/**
 * Installs the project's Prisma in the repository at `root`, as `npm ci` would for prisma-schema: the workspace's
 * schema engine and its manifest, in `node_modules`, which Git ignores there.
 */
export async function installPrisma(root) {
  for (const file of ['package.json', 'build/prisma_schema_build_bg.wasm']) {
    await mkdir(path.dirname(path.join(root, 'node_modules/prisma', file)), {recursive: true})
    await copyFile(path.join(prisma, file), path.join(root, 'node_modules/prisma', file))
  }
  await mkdir(path.join(root, '.git/info'), {recursive: true})
  await appendFile(path.join(root, '.git/info/exclude'), 'node_modules\n')
}

/** Runs Git in `root` without hooks. */
export const git = (root, ...args) => execFileSync('git', ['-c', 'core.hooksPath=/dev/null', ...args], {cwd: root, encoding: 'utf8'})

/** Commits everything in `root` and returns the commit. */
export const commit = root => {
  git(root, 'add', '--all')
  git(root, 'commit', '-qm', 'fixture')
  return git(root, 'rev-parse', 'HEAD').trim()
}

// Removed once the file's tests are done rather than after each test: a test's own after hooks, which stop the
// processes it started, run after the fixture's, and Windows refuses to remove a running process's directory.
const roots = []
after(() => Promise.all(roots.map(root => rm(root, {recursive: true, force: true, maxRetries: 10, retryDelay: 200}))))

/** A temporary Git repository holding the polyglot example, removed after the file's tests: `{root, before}`. */
export async function fixture() {
  const root = await mkdtemp(path.join(tmpdir(), 'projections-cli-'))
  roots.push(root)
  await cp(examples, root, {recursive: true})
  git(root, 'init', '-q')
  git(root, 'config', 'user.name', 'CLI test')
  git(root, 'config', 'user.email', 'cli@example.invalid')
  git(root, 'config', 'commit.gpgsign', 'false')
  return {root, before: commit(root)}
}

/** A definition using the removed module comparator, beside the polyglot example's valid ones. */
export const legacyDefinition = `{
  "id": "legacy",
  "title": "Legacy",
  "extractor": "repository-map",
  "renderer": "graph",
  "comparator": {
    "module": "dist/order.wasm"
  }
}
`
