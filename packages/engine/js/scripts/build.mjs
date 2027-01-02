import {spawnSync} from 'node:child_process'
import {mkdirSync, copyFileSync, chmodSync, writeFileSync} from 'node:fs'
import {fileURLToPath} from 'node:url'

const root = fileURLToPath(new URL('../../../../', import.meta.url))
const packageRoot = fileURLToPath(new URL('../', import.meta.url))
function run(command, args, env = process.env) {
  const result = spawnSync(command, args, {cwd: root, stdio: 'inherit', env})
  if (result.error) throw result.error
  if (result.status !== 0) process.exit(result.status ?? 1)
}
// Its own target directory: Cargo keeps one build of each workspace crate per target directory, and the CLI's build
// (more features of shared dependencies) and the comparators' (no `abi`, other flags) would each rebuild the Engine
// over this one, and everything above it, on every build.
const targetDirectory = 'target/engine'
run('cargo', ['build', '--locked', '--release', '--target-dir', targetDirectory, '-p', 'projections-engine', '--bin', 'projections-engine'])
run(
  'cargo',
  [
    'build',
    '--locked',
    '--release',
    '--target-dir',
    targetDirectory,
    '-p',
    'projections-engine',
    '--target',
    'wasm32-unknown-unknown',
    '--lib',
  ],
  {...process.env, CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS: '-C link-arg=--max-memory=4294967296'},
)
run(process.execPath, ['packages/comparators/default/scripts/build.mjs'])
run(process.execPath, ['packages/engine/js/scripts/validators.mjs'])
run(process.execPath, ['node_modules/typescript/bin/tsc', '-p', 'packages/engine/js/tsconfig.json'])
mkdirSync(`${packageRoot}/artifacts/native`, {recursive: true})
const executable = `projections-engine${process.platform === 'win32' ? '.exe' : ''}`
copyFileSync(`${root}/${targetDirectory}/release/${executable}`, `${packageRoot}/artifacts/native/${executable}`)
chmodSync(`${packageRoot}/artifacts/native/${executable}`, 0o755)
writeFileSync(
  `${packageRoot}/artifacts/native/platform.json`,
  `${JSON.stringify({platform: process.platform, arch: process.arch}, null, 2)}\n`,
)
copyFileSync(`${root}/${targetDirectory}/wasm32-unknown-unknown/release/projections_engine.wasm`, `${packageRoot}/artifacts/engine.wasm`)
copyFileSync(`${root}/packages/comparators/default/dist/default-comparator.wasm`, `${packageRoot}/artifacts/default-comparator.wasm`)
copyFileSync(`${root}/LICENSE`, `${packageRoot}/artifacts/LICENSE`)
// The same modules as JavaScript, for pages that may run neither WebAssembly nor Workers (js-transport.ts).
const {buildFactory} = await import('./js-engine.mjs')
await buildFactory(`${packageRoot}/artifacts/engine.wasm`, `${packageRoot}/artifacts/engine.factory.js`)
await buildFactory(`${packageRoot}/artifacts/default-comparator.wasm`, `${packageRoot}/artifacts/default-comparator.factory.js`)
// The notices cover the CLI's dependencies on every release platform, not only this build host.
const {crateNotices, noticeBuilds} = await import('../../../../tools/scripts/crate-notices.mjs')
writeFileSync(
  `${packageRoot}/artifacts/THIRD_PARTY_NOTICES.txt`,
  crateNotices({
    ...noticeBuilds().engine,
    title:
      'Third-party licenses for the bundled native and Wasm engines.\nIncludes the default comparator module, the rules interpreter and the native CLI dependencies of every release platform.',
  }),
)
// Only what the Wasm Engine and default comparator compile in: the notices of a page that runs them in a browser.
writeFileSync(
  `${packageRoot}/artifacts/THIRD_PARTY_NOTICES.wasm.txt`,
  crateNotices({
    ...noticeBuilds()['engine-wasm'],
    title: 'Third-party licenses for the Wasm Engine and default comparator (engine.wasm, default-comparator.wasm).',
  }),
)
