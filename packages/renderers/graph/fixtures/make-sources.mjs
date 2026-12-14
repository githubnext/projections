// Regenerates the source-change fixtures: two revisions of a small synthetic npm workspace whose lockfile moves
// packages to other sources, committed to a scratch Git repository and read by the workspace-dependencies extractor
// with the Projections CLI into `npm-sources-before.json` and `npm-sources-after.json`. Between them:
//
// - @acme/ui-kit stays at 3.2.0 but now comes from npm.example.net, a host no package came from before, with a new
//   integrity hash (a same-version host swap);
// - clsx moves from 2.1.0 to 2.1.1 and to npm.example.net too (a bump and a host swap);
// - debug stays at 4.3.4 but now comes from its Git repository instead of the registry;
// - ms, which debug pulls in, stays at 2.1.2 from the same registry with another integrity hash.
//
// The lockfiles are written here, not committed (repository lockfiles keep registry.npmjs.org URLs, see
// tools/scripts/lockfile-registry.mjs), and their integrity hashes are made up: SHA-512 digests of each package's name,
// version and revision.
//
//   node packages/renderers/graph/fixtures/make-sources.mjs [path/to/projections]
//
// Without a path the debug CLI is built with Cargo.
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {mkdirSync, mkdtempSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import path from 'node:path'
import {fileURLToPath} from 'node:url'

const here = path.dirname(fileURLToPath(import.meta.url))
const workspace = path.resolve(here, '../../../..')
let cli = process.argv[2] && path.resolve(process.argv[2])
if (!cli) {
  execFileSync('cargo', ['build', '-q', '-p', 'projections-cli'], {cwd: workspace, stdio: 'inherit'})
  cli = path.join(workspace, 'target/debug/projections')
}

const npmjs = 'https://registry.npmjs.org'
const mirror = 'https://npm.example.net'
const commit = '0123456789abcdef0123456789abcdef01234567'
const integrity = (name, version, revision) =>
  `sha512-${createHash('sha512').update(`${name}@${version}#${revision}`).digest('base64')}`
const tarball = (registry, name, version) => `${registry}/${name}/-/${name.split('/').pop()}-${version}.tgz`
const registryPackage = (name, version, {registry = npmjs, revision = 'before', dependencies} = {}) => ({
  version,
  resolved: tarball(registry, name, version),
  integrity: integrity(name, version, revision),
  ...(dependencies ? {dependencies} : {}),
})

/** One revision's files: the root, the web app and the API, and the lockfile npm would write for them. */
function revision(after) {
  const web = {react: '^18.3.1', '@acme/ui-kit': '3.2.0', clsx: after ? '^2.1.1' : '^2.1.0'}
  const api = {debug: after ? `github:debug-js/debug#${commit}` : '^4.3.4', zod: '^3.23.8'}
  const root = {name: 'storefront', version: '1.0.0', private: true, workspaces: ['packages/*']}
  const lock = {
    name: 'storefront',
    version: '1.0.0',
    lockfileVersion: 3,
    requires: true,
    packages: {
      '': {name: 'storefront', version: '1.0.0', workspaces: ['packages/*']},
      'node_modules/@shop/api': {resolved: 'packages/api', link: true},
      'node_modules/@shop/web': {resolved: 'packages/web', link: true},
      'node_modules/@acme/ui-kit': registryPackage('@acme/ui-kit', '3.2.0', after ? {registry: mirror, revision: 'after'} : {}),
      'node_modules/clsx': after
        ? registryPackage('clsx', '2.1.1', {registry: mirror, revision: 'after'})
        : registryPackage('clsx', '2.1.0'),
      'node_modules/debug': after
        ? {version: '4.3.4', resolved: `git+ssh://git@github.com/debug-js/debug.git#${commit}`, dependencies: {ms: '2.1.2'}}
        : registryPackage('debug', '4.3.4', {dependencies: {ms: '2.1.2'}}),
      'node_modules/js-tokens': registryPackage('js-tokens', '4.0.0'),
      'node_modules/loose-envify': registryPackage('loose-envify', '1.4.0', {dependencies: {'js-tokens': '^3.0.0 || ^4.0.0'}}),
      'node_modules/ms': registryPackage('ms', '2.1.2', after ? {revision: 'after'} : {}),
      'node_modules/react': registryPackage('react', '18.3.1', {dependencies: {'loose-envify': '^1.1.0'}}),
      'node_modules/zod': registryPackage('zod', '3.23.8'),
      'packages/api': {name: '@shop/api', version: '1.0.0', dependencies: api},
      'packages/web': {name: '@shop/web', version: '1.0.0', dependencies: web},
    },
  }
  return {
    'package.json': root,
    'packages/web/package.json': {name: '@shop/web', version: '1.0.0', dependencies: web},
    'packages/api/package.json': {name: '@shop/api', version: '1.0.0', dependencies: api},
    'package-lock.json': lock,
  }
}

const repository = mkdtempSync(path.join(tmpdir(), 'projections-source-fixtures-'))
const git = (...args) =>
  execFileSync('git', ['-c', 'user.name=Fixtures', '-c', 'user.email=fixtures@example.com', ...args], {cwd: repository})
try {
  git('init', '-q')
  const revisions = ['before', 'after']
  for (const name of revisions) {
    for (const [file, content] of Object.entries(revision(name === 'after'))) {
      mkdirSync(path.dirname(path.join(repository, file)), {recursive: true})
      writeFileSync(path.join(repository, file), `${JSON.stringify(content, null, 2)}\n`)
    }
    git('add', '-A')
    git('commit', '-qm', name)
  }
  for (const [index, name] of revisions.entries()) {
    const commitish = `HEAD~${revisions.length - 1 - index}`
    const saved = JSON.parse(execFileSync(cli, ['show', commitish, '-p', 'workspace-dependencies', '--json'], {cwd: repository, encoding: 'utf8'}))
    writeFileSync(path.join(here, `npm-sources-${name}.json`), `${JSON.stringify(saved.extraction, null, 2)}\n`)
  }
} finally {
  rmSync(repository, {recursive: true, force: true})
}
