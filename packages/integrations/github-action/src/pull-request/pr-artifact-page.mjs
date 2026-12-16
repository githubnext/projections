// The compare command's page for a pull request's Artifacts tab: written beside the comparison, kept only when the CLI
// wrote it whole and GitHub would take it. No dependencies.
import {existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync} from 'node:fs'
import path from 'node:path'
import {sha256} from '../lib.mjs'
import {maxPrArtifactBytes, prArtifactPath} from './lib.mjs'

/**
 * Writes projection `id`'s page into the comparison directory `out` with `draw(pictures, file)`, which runs the CLI's
 * `--pr-artifact` with its images drawn into the scratch directory `pictures` and returns the run's result, if it ran;
 * `describe` says why a failed run failed. Returns `{prArtifact}`, the page's path in `out` and SHA-256, or nothing,
 * warning why, when it failed or is larger than GitHub takes.
 * @param {{temporary: string, draw: (pictures: string, file: string) => Promise<{status: number | null} | undefined>, describe: (result: any) => string, warn: (message: string) => void}} options
 */
export async function writePrArtifact(out, id, {temporary, draw, describe, warn}) {
  const page = prArtifactPath(id)
  const file = path.join(out, page)
  mkdirSync(path.dirname(file), {recursive: true})
  const pictures = mkdtempSync(path.join(temporary, 'projections-pr-artifact-'))
  try {
    const problem = runProblem(await draw(pictures, file), describe) ?? (existsSync(file) ? undefined : 'the CLI wrote no page')
    if (problem) {
      return discard(file, warn, `Couldn't write its pull request artifact: ${problem}`)
    }
    const bytes = readFileSync(file)
    if (bytes.length > maxPrArtifactBytes) {
      return discard(file, warn, `Its pull request artifact is ${bytes.length} bytes, more than GitHub takes (${maxPrArtifactBytes})`)
    }
    return {prArtifact: {path: page, sha256: sha256(bytes)}}
  } finally {
    rmSync(pictures, {recursive: true, force: true})
  }
}

/** What went wrong with the CLI's run, if anything. */
function runProblem(result, describe) {
  if (!result) return 'the CLI drew nothing'
  return result.status === 0 ? undefined : describe(result)
}

function discard(file, warn, message) {
  rmSync(file, {force: true})
  warn(message)
  return {}
}
