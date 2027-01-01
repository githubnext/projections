// Checks `@githubnext/projections-prisma` as it would be published: `npm pack`s it and the SDK it pins (or, with
// --release DIR, takes both tarballs a release attaches from DIR, named for this checkout's versions), then
//
// 1. the tarball holds only the built entries and their declarations, and the manifest, license and readme: no
//    sources, tests, source maps, front matter, devDependencies or install scripts, and no file names a path on the
//    machine that built it;
// 2. (unless --contents) installed into a scratch project outside the repository together with the SDK's tarball, as
//    its README says to install it, every export resolves and loads in Node, every entry's types check under
//    `moduleResolution` `bundler` and `node16`, and the default extractor, run as Projections runs a custom extractor
//    (a request on stdin, the extraction on stdout), extracts the shop fixture exactly as the package's own tests do.
//
//   node scripts/check-pack.mjs [--contents] [--keep] [--release DIR]
//
// Build the SDK and this package first (`npm run build` in each).
import {execFileSync, spawnSync} from 'node:child_process'
import {copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {basename, join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'
import {packPublished, repositoryRoot, tarballName} from '../../../sdk/scripts/manifest.mjs'

const options = new Set()
let release
const cliArgs = process.argv.slice(2)
while (cliArgs.length) {
  const option = cliArgs.shift()
  if (option === '--release') {
    if (!cliArgs.length) throw new Error('--release needs a directory')
    release = resolve(cliArgs.shift())
  } else if (['--contents', '--keep'].includes(option)) options.add(option)
  else throw new Error(`Unknown option ${option}`)
}
const root = fileURLToPath(new URL('../', import.meta.url))
const sdkRoot = join(repositoryRoot, 'packages/sdk')
const manifest = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'))
const sdkManifest = JSON.parse(readFileSync(join(sdkRoot, 'package.json'), 'utf8'))
// Windows' own tar (bsdtar): Git Bash's GNU tar, first on PATH there, reads a drive letter as a remote host.
const tar = process.platform === 'win32' ? join(process.env.SystemRoot ?? 'C:\\Windows', 'System32', 'tar.exe') : 'tar'
const npmCli = process.env.npm_execpath
// Scratch installs use the registry this workspace uses, wherever they are.
const registry = /^registry=(.+)$/mu.exec(readFileSync(join(repositoryRoot, '.npmrc'), 'utf8'))?.[1]
// npm retries a request that fails on the network or with a 5xx, never a missing version; a few more times here.
const env = {
  ...process.env,
  ...(registry && !process.env.npm_config_registry ? {npm_config_registry: registry} : {}),
  npm_config_fetch_retries: process.env.npm_config_fetch_retries ?? '5',
}
const npm = (args, cwd) =>
  execFileSync(npmCli ? process.execPath : 'npm', npmCli ? [npmCli, ...args] : args, {
    cwd,
    env,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  })
const step = text => console.log(`\n▸ ${text}`)
const failures = []
const fail = text => failures.push(text)

/** The files `exports` names: each target, or each condition's. */
const exportedFiles = exports => Object.values(exports).flatMap(target => (typeof target === 'string' ? [target] : Object.values(target)))

const scratch = mkdtempSync(join(tmpdir(), 'projections-prisma-package-'))
try {
  /** The package in `directory` (`packageManifest`) as a tarball in the scratch directory: the release's, or packed now. */
  const tarballOf = (directory, packageManifest) => {
    const filename = tarballName(packageManifest)
    if (release) {
      const given = join(release, filename)
      if (!existsSync(given)) throw new Error(`${release} has no ${filename}, the tarball a release attaches at this checkout's version`)
      copyFileSync(given, join(scratch, filename))
      return join(scratch, filename)
    }
    const unbuilt = exportedFiles(packageManifest.exports).find(
      target => target.startsWith('./dist/') && !existsSync(join(directory, target)),
    )
    if (unbuilt) throw new Error(`${unbuilt} isn't built: run npm run build in ${directory} first`)
    const packed = packPublished(scratch, npm, directory)
    if (packed.filename !== filename) fail(`npm packed ${packed.filename}, not ${filename}`)
    return join(scratch, packed.filename)
  }

  step(release ? `The tarballs in ${release}` : 'npm pack')
  const tarball = tarballOf(root, manifest)
  const sdkTarball = tarballOf(sdkRoot, sdkManifest)
  const unpacked = join(scratch, 'unpacked')
  mkdirSync(unpacked)
  execFileSync(tar, ['-xzf', tarball, '-C', unpacked])
  const files = execFileSync(tar, ['-tzf', tarball], {encoding: 'utf8'})
    .split(/\r?\n/u)
    .filter(file => file && !file.endsWith('/'))
    .map(file => file.replace(/^package\//u, ''))
    .toSorted()
  console.log(`${basename(tarball)}: ${files.length} files`)
  for (const file of files) console.log(`  ${file}`)

  step('Contents')
  const allowed = [/^package\.json$/u, /^LICENSE$/u, /^README\.md$/u, /^dist\/([a-z-]+\/)?[a-z-]+\.(js|d\.ts)$/u]
  for (const file of files) if (!allowed.some(pattern => pattern.test(file))) fail(`The tarball has a file it shouldn't: ${file}`)
  for (const required of ['README.md', 'LICENSE']) if (!files.includes(required)) fail(`The tarball has no ${required}`)
  for (const target of exportedFiles(manifest.exports)) {
    if (!files.includes(target.replace(/^\.\//u, ''))) fail(`${target} is exported but not in the tarball`)
  }
  const machine = [repositoryRoot.replace(/[\\/]$/u, ''), process.env.HOME].filter(path => path && path.length > 1)
  for (const file of files) {
    const text = readFileSync(join(unpacked, 'package', file), 'utf8')
    for (const path of machine) if (text.includes(path)) fail(`${file} includes a path on this machine (${path})`)
    if (/sourceMappingURL=/u.test(text)) fail(`${file} references a source map`)
  }
  if (readFileSync(join(unpacked, 'package/README.md'), 'utf8').startsWith('---')) fail('The published README has front matter')
  const packedManifest = JSON.parse(readFileSync(join(unpacked, 'package/package.json'), 'utf8'))
  for (const hook of ['preinstall', 'install', 'postinstall', 'prepare']) {
    if (packedManifest.scripts?.[hook]) fail(`package.json has a ${hook} script`)
  }
  if (packedManifest.devDependencies) fail('The published package.json has devDependencies')
  if (packedManifest.private) fail('The published package.json is private')
  if (packedManifest.version !== manifest.version) {
    fail(`The tarball is ${packedManifest.version}, the checkout's package ${manifest.version}`)
  }
  // It releases with the SDK, and requires exactly the SDK released with it.
  const sdkRange = packedManifest.peerDependencies?.[sdkManifest.name]
  if (sdkRange !== sdkManifest.version) {
    fail(`It requires ${sdkManifest.name} ${sdkRange}, not ${sdkManifest.version}, the SDK it releases with`)
  }

  if (!options.has('--contents')) {
    step('Install the tarball with the SDK tarball, as its README says')
    const consumer = join(scratch, 'consumer')
    mkdirSync(consumer)
    writeFileSync(join(consumer, 'package.json'), JSON.stringify({name: 'consumer', private: true, type: 'module'}, null, 2))
    const version = name => JSON.parse(readFileSync(join(repositoryRoot, 'node_modules', name, 'package.json'), 'utf8')).version
    const install = ['install', '--save-dev', '--no-audit', '--no-fund', '--ignore-scripts']
    npm([...install, tarball, sdkTarball], consumer)
    npm([...install, ...['typescript', '@types/node'].map(name => `${name}@${version(name)}`)], consumer)

    step('Every export resolves and loads in Node')
    // The entry points a definition's command runs read a request from stdin as they load, so those only resolve.
    const entries = Object.entries(manifest.exports).map(([key, target]) => ({
      entry: `${manifest.name}${key.slice(1)}`,
      load: typeof target !== 'string',
    }))
    writeFileSync(
      join(consumer, 'load.mjs'),
      `for (const {entry, load} of ${JSON.stringify(entries)}) {
  const url = import.meta.resolve(entry)
  if (load) {
    const module = await import(entry)
    if (!Object.keys(module).length) throw new Error(entry + ' exports nothing')
  }
  console.log('  ' + entry + ' → ' + url.slice(url.indexOf('node_modules/')))
}
`,
    )
    try {
      process.stdout.write(execFileSync(process.execPath, ['load.mjs'], {cwd: consumer, encoding: 'utf8'}))
    } catch (error) {
      fail(`An export doesn't load in Node: ${error.stderr || error.message}`)
    }

    step('Types resolve under moduleResolution bundler and node16')
    const typed = Object.entries(manifest.exports).filter(([, target]) => typeof target === 'object' && target.types)
    writeFileSync(
      join(consumer, 'index.ts'),
      `${typed.map(([key], index) => `import * as entry${index} from '${manifest.name}${key.slice(1)}'`).join('\n')}
import type {ContractStage} from '${manifest.name}'
import type {SchemaStage} from '${manifest.name}/schema'
export const entries = [${typed.map((_, index) => `entry${index}`).join(', ')}]
export const stages: [ContractStage | undefined, SchemaStage | undefined] = [undefined, undefined]
`,
    )
    const tsc = join(consumer, 'node_modules/typescript/bin/tsc')
    for (const [module, moduleResolution] of [
      ['esnext', 'bundler'],
      ['node16', 'node16'],
    ]) {
      const args = [
        tsc,
        '--noEmit',
        '--strict',
        '--types',
        'node',
        '--target',
        'es2023',
        '--module',
        module,
        '--moduleResolution',
        moduleResolution,
      ]
      try {
        execFileSync(process.execPath, [...args, 'index.ts'], {cwd: consumer, encoding: 'utf8'})
        console.log(`  ${moduleResolution}: ok`)
      } catch (error) {
        fail(`The types don't check under moduleResolution ${moduleResolution}:\n${error.stdout || error.message}`)
      }
    }

    step('The default extractor extracts a contract')
    const shop = join(scratch, 'shop')
    cpSync(join(root, 'test/fixtures/shop'), shop, {recursive: true})
    // The SDK lists a working tree's files with Git, as in the repository a team runs it in.
    execFileSync('git', ['init', '--quiet'], {cwd: shop})
    const script = join(consumer, 'node_modules', manifest.name, 'dist/run.js')
    const inputs = {contract: 'prisma/contract.json'}
    const request = {
      protocolVersion: 0,
      projection: {id: 'schema', definition: {id: 'schema', extractor: {command: ['node', script]}, renderer: 'database', inputs}},
      repository: {root: shop, revision: {kind: 'working-tree', ref: 'WORKTREE', commit: 'fixture', dirty: false}},
      capabilities: {trusted: false, network: false},
    }
    // As the runner runs it, but with nothing preloaded: the SDK it imports is the one installed beside it.
    const child = spawnSync(process.execPath, [script], {
      cwd: consumer,
      input: JSON.stringify(request),
      encoding: 'utf8',
      env: {PATH: process.env.PATH},
    })
    const expected = readFileSync(join(shop, 'expected.json'), 'utf8')
    if (child.status !== 0) fail(`The default extractor failed (${child.status}): ${child.stderr || child.stdout}`)
    else if (`${JSON.stringify(JSON.parse(child.stdout), null, 2)}\n` !== expected) {
      fail("The default extractor's extraction of the shop fixture isn't test/fixtures/shop/expected.json")
    } else console.log(`  ${JSON.parse(expected).entities.length} entities, as test/fixtures/shop/expected.json`)
  }
} finally {
  if (options.has('--keep')) console.log(`\nKept ${scratch}`)
  else rmSync(scratch, {recursive: true, force: true})
}

if (failures.length) {
  console.error(`\n${failures.length} ${failures.length === 1 ? 'problem' : 'problems'}:`)
  for (const failure of failures) console.error(`  ✗ ${failure}`)
  process.exit(1)
}
console.log(`\n${manifest.name} is ready to ship`)
