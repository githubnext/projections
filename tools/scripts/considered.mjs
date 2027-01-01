// Runs Considered (https://github.com/quitepicky/considered), which holds every hand-written file to the standards in
// .considered.yaml: size, line length, code lines and complexity, with each documented exception a variance.
//
// It uses the pinned release: the copy `install` downloaded (from GitHub, checksum verified, into the user cache), or
// a `considered` on PATH at the pinned version. CONSIDERED names a binary to use instead.
//
//   node tools/scripts/considered.mjs [check] [--json|--sarif]   check the repository (npm run check:considered), and
//                                                                 that no variance allows more than its file has
//   node tools/scripts/considered.mjs lower                      step each variance down to its file's actual value,
//                                                                 and lay the file out as `format` does
//   node tools/scripts/considered.mjs format                     sort the variances and put a blank line before each
//   node tools/scripts/considered.mjs install                    download the pinned release for this platform
//   node tools/scripts/considered.mjs --where                    print the binary it would run, or fail
//   node tools/scripts/considered.mjs --version                  print the pinned version
//   node tools/scripts/considered.mjs <args…>                    any other considered command, such as `variance add`
import {createHash} from 'node:crypto'
import {existsSync, mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync} from 'node:fs'
import {homedir} from 'node:os'
import {delimiter, dirname, join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {spawnSync} from 'node:child_process'

const root = fileURLToPath(new URL('../../', import.meta.url))
const version = 'v0.1.6'
const repository = 'quitepicky/considered'
// From the release's checksums.txt.
const archives = {
  'darwin-x64': ['darwin_amd64.tar.gz', '60f5330be5844f522fdf826aac45bd13cda7089461a172797306a60677151dfe'],
  'darwin-arm64': ['darwin_arm64.tar.gz', '862cb7dd6421d2552b340dd5e1886b41e84aa88c757c0823b4c7f4171c7f7de3'],
  'linux-x64': ['linux_amd64.tar.gz', 'd591883f64af78c88c5f20cc6bf161ce0df9ed057f93292ba092b55e9464330d'],
  'linux-arm64': ['linux_arm64.tar.gz', '737cadb511268d980a6e4a7feb4eeab830ad0adf4b56828f0a8867e5125e1803'],
  'win32-x64': ['windows_amd64.zip', '1a39dc74626db5b354c3ec2017c9f11b31e440e92cc132608e61bdb1d7df3da5'],
  'win32-arm64': ['windows_arm64.zip', 'cd29ac2f8d73ffa99c07f636d52a5d3923e731743848ea4acaa2eb2b66ec7143'],
}
const exe = process.platform === 'win32' ? '.exe' : ''

function cacheDirectory() {
  const base =
    process.platform === 'win32'
      ? (process.env['LOCALAPPDATA'] ?? join(homedir(), 'AppData', 'Local'))
      : process.platform === 'darwin'
        ? join(homedir(), 'Library', 'Caches')
        : (process.env['XDG_CACHE_HOME'] ?? join(homedir(), '.cache'))
  return join(base, 'projections', 'considered', version)
}

const versionOf = binary => spawnSync(binary, ['version'], {encoding: 'utf8'}).stdout?.trim()

/** The binary to run, or undefined with the reason. */
function resolve() {
  const named = process.env['CONSIDERED']
  if (named) return existsSync(named) ? {binary: named} : {reason: `CONSIDERED names ${named}, which doesn't exist`}
  const cached = join(cacheDirectory(), `considered${exe}`)
  if (existsSync(cached)) return {binary: cached}
  const onPath = versionOf(`considered${exe}`)
  if (onPath === version) return {binary: `considered${exe}`}
  return {reason: onPath ? `considered on PATH is ${onPath}, not the pinned ${version}` : `considered ${version} is not installed`}
}

function considered(args, options = {stdio: 'inherit'}) {
  const found = resolve()
  if (!found.binary) {
    console.error(`${found.reason}. Run \`node tools/scripts/considered.mjs install\` (it downloads the pinned release from GitHub and`)
    console.error(`verifies its checksum), or install ${version} from https://github.com/${repository}/releases.`)
    process.exit(2)
  }
  // considered runs its companion considered-scc from PATH; it ships beside the binary.
  const directory = dirname(found.binary)
  const env = directory === '.' ? process.env : {...process.env, PATH: `${directory}${delimiter}${process.env['PATH'] ?? ''}`}
  const result = spawnSync(found.binary, args, {cwd: root, env, maxBuffer: 64 * 1024 * 1024, ...options})
  if (result.error) throw result.error
  return result
}

const run = args => process.exit(considered(args).status ?? 1)

/** The JSON report of `considered check` and the variances in .considered.yaml it shows to be stale. */
/**
 * The variance checks (tools/scripts/considered-variances.mjs), which read YAML: undefined before `npm ci`, as when CI
 * checks the standards first, before installing anything (npm run check:considered checks them after).
 */
async function variances() {
  try {
    return await import('./considered-variances.mjs')
  } catch (error) {
    if (error.code !== 'ERR_MODULE_NOT_FOUND') throw error
    console.error('Variances not checked: they need the dependencies installed (npm ci); npm run check:considered checks them.')
    return undefined
  }
}

/** The JSON report of `considered check` and, with `checks`, the variances in .considered.yaml it shows to be stale. */
function measure(checks) {
  const result = considered(['check', '--json'], {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe']})
  let report
  try {
    report = JSON.parse(result.stdout)
  } catch {
    process.stderr.write(result.stderr)
    process.exit(result.status || 2)
  }
  const config = readFileSync(join(root, '.considered.yaml'), 'utf8')
  return {result, report, config, stale: checks ? checks.staleVariances(checks.configuration(config), report) : []}
}

// The repository's standards, then its variances: each only steps down (tools/scripts/considered-variances.mjs).
async function check(args) {
  if (args.includes('--sarif')) run(['check', ...args])
  const json = args.includes('--json')
  if (!json) {
    const status = considered(['check', ...args]).status
    if (status !== 0) process.exit(status ?? 1)
  }
  const checks = await variances()
  if (!json && !checks) return
  const {result, report, config, stale} = measure(checks)
  // Laid out as every writer lays it out, so changes to neighboring variances merge without a conflict.
  const layout = checks?.layoutProblem(config)
  if (json) {
    process.stderr.write(result.stderr)
    console.log(JSON.stringify({...report, stale, ...(layout ? {layout} : {})}, null, 2))
  } else {
    for (const variance of stale) console.log(checks.describe(variance))
    if (layout) console.log(layout)
  }
  // Not process.exit, which would cut a long report off before a pipe takes it all.
  process.exitCode = result.status || (stale.length || layout ? 1 : 0)
}

/** Lays .considered.yaml out (tools/scripts/considered-variances.mjs), as after `considered variance add`. */
async function format() {
  const checks = await variances()
  if (!checks) process.exit(2)
  const file = join(root, '.considered.yaml')
  const text = readFileSync(file, 'utf8')
  const laidOut = checks.layout(text)
  if (laidOut === text) return console.log('.considered.yaml is laid out')
  writeFileSync(file, laidOut)
  console.log('Laid out .considered.yaml: its variances sorted by path, with a blank line before each')
}

async function stepDown() {
  const checks = await variances()
  if (!checks) process.exit(2)
  const {config, stale} = measure(checks)
  // Laid out whether or not a variance steps down, so this one command fixes every failure of the variance checks.
  const lowered = checks.lower(config, stale)
  if (lowered !== config) writeFileSync(join(root, '.considered.yaml'), lowered)
  if (!stale.length) {
    return console.log(`Every variance in .considered.yaml is at its file’s actual value${lowered === config ? '' : '; laid the file out'}`)
  }
  for (const {subject, metric, approved, actual} of stale) {
    console.log(`${subject}: ${metric} ${actual === undefined ? 'variance removed' : `${approved.max ?? approved.min} → ${actual}`}`)
  }
}

async function install() {
  const archive = archives[`${process.platform}-${process.arch}`]
  if (!archive) throw new Error(`No considered ${version} release for ${process.platform}-${process.arch}`)
  const [suffix, sha256] = archive
  const name = `considered_${version}_${suffix}`
  const target = cacheDirectory()
  if (existsSync(join(target, `considered${exe}`))) return console.log(`considered ${version} is already installed in ${target}`)
  const response = await fetch(`https://github.com/${repository}/releases/download/${version}/${name}`)
  if (!response.ok) throw new Error(`Downloading ${name} failed: ${response.status} ${response.statusText}`)
  const bytes = Buffer.from(await response.arrayBuffer())
  const actual = createHash('sha256').update(bytes).digest('hex')
  if (actual !== sha256) throw new Error(`${name} has checksum ${actual}, not the pinned ${sha256}`)
  mkdirSync(dirname(target), {recursive: true})
  const scratch = mkdtempSync(join(dirname(target), 'download-'))
  try {
    writeFileSync(join(scratch, name), bytes)
    // tar extracts both archive kinds (bsdtar on macOS and Windows).
    const extracted = spawnSync('tar', ['-xf', name], {cwd: scratch, stdio: 'inherit'})
    if (extracted.status !== 0) throw new Error(`Extracting ${name} failed`)
    const unpacked = join(scratch, name.replace(/\.(tar\.gz|zip)$/u, ''))
    if (!existsSync(join(unpacked, `considered${exe}`))) throw new Error(`${name} has no considered${exe}`)
    renameSync(unpacked, target)
  } finally {
    rmSync(scratch, {recursive: true, force: true})
  }
  console.log(`Installed considered ${version} in ${target}`)
}

const [command, ...rest] = process.argv.slice(2)
if (command === 'install') await install()
else if (command === 'lower') await stepDown()
else if (command === 'format') await format()
else if (command === '--version') console.log(version)
else if (command === '--where') {
  const found = resolve()
  if (!found.binary) {
    console.error(found.reason)
    process.exit(1)
  }
  console.log(found.binary)
} else if (command === undefined || command.startsWith('-')) await check(process.argv.slice(2))
else if (command === 'check') await check(rest)
else run([command, ...rest])
