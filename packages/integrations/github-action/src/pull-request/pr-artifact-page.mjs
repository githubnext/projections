// The compare command's page for a pull request's Artifacts tab: written beside the comparison, kept only when the CLI
// wrote it whole. One larger than GitHub takes is kept with a warning, for the artifact command to leave out and the
// comment to say why. No dependencies.
import {existsSync, mkdirSync, readFileSync, rmSync} from 'node:fs'
import path from 'node:path'
import {sha256} from '../lib.mjs'
import {maxPrArtifactBytes, prArtifactPath} from './lib.mjs'

/**
 * Writes projection `id`'s page into the comparison directory `out` with `write(file)`, which runs the CLI's
 * `--pr-artifact` and returns the run's result; `describe` says why a failed run failed. Returns `{prArtifact}`, the
 * page's path in `out` and SHA-256, or nothing, warning why, when it failed. A page larger than GitHub takes is kept,
 * with a warning: the artifact command doesn't publish it, and lists it among those it couldn't.
 * @param {{write: (file: string) => Promise<{status: number | null}>, describe: (result: any) => string, warn: (message: string) => void}} options
 */
export async function writePrArtifact(out, id, {write, describe, warn}) {
  const page = prArtifactPath(id)
  const file = path.join(out, page)
  mkdirSync(path.dirname(file), {recursive: true})
  const result = await write(file)
  const problem = (result.status === 0 ? undefined : describe(result)) ?? (existsSync(file) ? undefined : 'the CLI wrote no page')
  if (problem) return discard(file, warn, `Couldn't write its pull request artifact: ${problem}`)
  const bytes = readFileSync(file)
  if (bytes.length > maxPrArtifactBytes) {
    warn(`Its pull request artifact is ${bytes.length} bytes, more than GitHub takes (${maxPrArtifactBytes}); it won't be published`)
  }
  return {prArtifact: {path: page, sha256: sha256(bytes)}}
}

function discard(file, warn, message) {
  rmSync(file, {force: true})
  warn(message)
  return {}
}
