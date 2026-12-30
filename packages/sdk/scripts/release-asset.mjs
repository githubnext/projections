// Packs each npm package a release attaches (NPM_PACKAGES in manifest.mjs: @githubnext/projections-sdk and
// @githubnext/projections-prisma) as published for the release proof job, which attaches each to the GitHub release
// beside the CLI's executables, with its own .sha256. Renderers and extractors depend on them by URL until npm
// publishing is approved (docs/contracts/packages.md).
//
//   node packages/sdk/scripts/release-asset.mjs OUTPUT [DIRECTORY...]
//
// DIRECTORY names one of them by its directory from the repository root (packages/sdk); without one, it packs each.
// Build each package first (`npm run build` in it). Writes OUTPUT/<npm pack's name>-VERSION.tgz for each, such as
// githubnext-projections-sdk-VERSION.tgz, with its .sha256, and, with the SDK, OUTPUT/asset-name (the SDK's file name,
// for the workflow).
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {existsSync, mkdirSync, readFileSync, writeFileSync} from 'node:fs'
import {join, resolve} from 'node:path'
import {NPM_PACKAGES, packPublished, repositoryRoot} from './manifest.mjs'

const [output, ...chosen] = process.argv.slice(2)
if (!output) throw new Error('Usage: release-asset.mjs OUTPUT [DIRECTORY...]')
const unknown = chosen.find(directory => !NPM_PACKAGES.includes(directory))
if (unknown) throw new Error(`${unknown} is not one of the npm packages a release attaches: ${NPM_PACKAGES.join(', ')}`)
const destination = resolve(output)
mkdirSync(destination, {recursive: true})
const npmCli = process.env.npm_execpath
const npm = (args, cwd) =>
  execFileSync(npmCli ? process.execPath : 'npm', npmCli ? [npmCli, ...args] : args, {
    cwd,
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'inherit'],
  })
for (const directory of chosen.length ? chosen : NPM_PACKAGES) {
  const root = join(repositoryRoot, directory)
  const manifest = JSON.parse(readFileSync(join(root, 'package.json'), 'utf8'))
  // Every file the package exports is built output, so one missing means the package wasn't built.
  const exported = Object.values(manifest.exports)
    .flatMap(target => (typeof target === 'string' ? [target] : Object.values(target)))
    .filter(target => target.startsWith('./dist/'))
  const missing = exported.find(target => !existsSync(join(root, target)))
  if (missing) throw new Error(`${missing} isn't built: run npm run build in ${directory}/ first`)
  const {filename} = packPublished(destination, npm, root)
  const digest = createHash('sha256')
    .update(readFileSync(join(destination, filename)))
    .digest('hex')
  writeFileSync(join(destination, `${filename}.sha256`), `${digest}  ${filename}\n`)
  if (directory === 'packages/sdk') writeFileSync(join(destination, 'asset-name'), filename)
  console.log(`${filename} (sha256 ${digest})`)
}
