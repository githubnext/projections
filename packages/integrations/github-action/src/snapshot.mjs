// Renders the projections the `snapshots` input lists as PNGs, light and dark,
// each laid out once and drawn in both color modes, from the documents collect.mjs
// saved: the projected commit's extractions. No extractor runs again, and no
// token is available to this step; renderers, the repository's custom ones
// included, run sandboxed in the runner's own Chrome.
import {spawnSync} from 'node:child_process'
import {appendFileSync, mkdirSync, readFileSync, rmSync, writeFileSync} from 'node:fs'
import path from 'node:path'
import {legacyTrust} from './events.mjs'
import {drawColorModes, sha256, snapshotIds, snapshotIndex, snapshotName, snapshotNotes, snapshotPlan} from './lib.mjs'
import {maxWidthInput} from './max-width.mjs'

const environment = process.env
const output = (name, value) => {
  if (environment.GITHUB_OUTPUT) appendFileSync(environment.GITHUB_OUTPUT, `${name}=${value}\n`)
}
const temporary = environment.RUNNER_TEMP
const cli = environment.PROJECTIONS_CLI
const manifestPath = environment.PROJECTIONS_MANIFEST
if (!temporary || !cli || !manifestPath) throw new Error('RUNNER_TEMP, PROJECTIONS_CLI and PROJECTIONS_MANIFEST must be set')
const repo = path.resolve(environment.INPUT_WORKING_DIRECTORY || '.')
const artifact = path.dirname(manifestPath)
const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'))
const ids = snapshotIds(environment.INPUT_SNAPSHOTS)
const maxWidth = maxWidthInput(environment.INPUT_MAX_WIDTH)
// With trust: true, a CLI from before 0.17 draws a custom renderer only with --trust; collect.mjs already logged why.
const requested = environment.INPUT_TRUST === 'true'
const {trust} = legacyTrust(
  requested ? environment.PROJECTIONS_CLI_VERSION?.trim() || spawnSync(cli, ['--version'], {encoding: 'utf8'}).stdout?.trim() : undefined,
  requested,
)

const directory = path.join(temporary, 'projections-snapshots')
rmSync(directory, {recursive: true, force: true})
mkdirSync(directory, {recursive: true})
const {renders, skipped} = snapshotPlan(manifest, ids)
for (const {id, reason} of skipped) console.log(`::warning title=Projection snapshot ${id}::No snapshot: ${reason}`)

const snapshots = []
const failed = []
/** Runs the CLI's `show` on `document` with `drawing`, the options saying what to draw where. */
function draw(document, drawing) {
  const args = ['-C', repo, 'show', '--from', document, ...drawing]
  if (trust) args.push('--trust')
  // Chrome won't start as root with its sandbox; only an explicit opt-in turns it off.
  if (environment.INPUT_BROWSER_NO_SANDBOX === 'true') args.push('--browser-no-sandbox')
  console.log(`projections ${args.join(' ')}`)
  const result = spawnSync(cli, args, {
    cwd: repo,
    encoding: 'utf8',
    env: {...environment, ...(environment.INPUT_BROWSER ? {PROJECTIONS_BROWSER: environment.INPUT_BROWSER} : {})},
  })
  if (result.error) throw result.error
  return result
}
for (const render of renders) {
  const document = path.join(artifact, render.path)
  const runs = await drawColorModes(directory, render.id, drawing => draw(document, drawing), {maxWidth})
  for (const {colorModes, result} of runs) {
    if (result.stderr) process.stderr.write(result.stderr)
    if (result.status !== 0) {
      // The error's own line; a hint or the extractor's stderr may follow it.
      const lines = (result.stderr || `exit status ${result.status}`).trim().split(/\r?\n/u)
      const message = (lines.findLast(line => /^projections: (?!(?:note|warning): )/u.test(line)) ?? lines.at(-1)).replace(
        /^projections: /u,
        '',
      )
      console.log(`::warning title=Projection snapshot ${render.id}::${message}`)
      for (const colorMode of colorModes) failed.push({id: render.id, colorMode, message})
      continue
    }
    // Such as that the image draws the content too small to read, or cuts it off: kept with the snapshot, and warnings
    // shown on the run.
    const notes = snapshotNotes(result.stderr)
    for (const {message} of notes.filter(note => note.severity === 'warning')) {
      console.log(`::warning title=Projection snapshot ${render.id}::${message}`)
    }
    for (const colorMode of colorModes) {
      const name = snapshotName(render.id, colorMode)
      snapshots.push({
        id: render.id,
        colorMode,
        path: name,
        sha256: sha256(readFileSync(path.join(directory, name))),
        ...(notes.length ? {notes} : {}),
      })
    }
  }
}
writeFileSync(
  path.join(directory, snapshotIndex),
  `${JSON.stringify({format: 'projections.snapshots', version: 1, subject: manifest.subject, snapshots, skipped, failed}, null, 2)}\n`,
)
output('directory', directory)
output('count', snapshots.length)
output('failed', failed.length)
