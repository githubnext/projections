// A projection's custom renderer in the artifact the Action writes (version 3): its output's files, each distinct one
// once by its SHA-256, and its manifest entry. No dependencies.
import {createHash} from 'node:crypto'
import {place, rendererCopy} from './artifact.mjs'

const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')

/**
 * Adds a projection's custom renderer, as the CLI's batch has it, to `renderers` (by repository path) and its files to
 * `files`, each distinct file once by its SHA-256: its output if the run built it, else why it didn't (its diagnostics,
 * bounded by `diagnostics`). Returns the path the projection references it by. Two projections drawn by one renderer
 * share its entry; they must agree on it.
 */
export function packRenderer(renderer, renderers, files, diagnostics) {
  const {path, status} = renderer
  if (typeof path !== 'string' || !path) throw new Error('A batch renderer has no path')
  let entry
  if (status === 'built') {
    const file = (kind, base64) => {
      const contents = Buffer.from(base64, 'base64')
      const digest = sha256(contents)
      const name = rendererCopy(kind, digest)
      if (!files.has(name)) place(files, name, contents)
      return {sha256: digest, bytes: contents.length}
    }
    entry = {
      path,
      status,
      inputs: renderer.inputs,
      document: file('document', renderer.document),
      ...(renderer.notices ? {notices: file('notices', renderer.notices)} : {}),
      manifest: renderer.manifest,
    }
  } else if (status === 'not-produced' || status === 'error') {
    entry = {path, status, ...(renderer.inputs ? {inputs: renderer.inputs} : {}), diagnostics: diagnostics(renderer.diagnostics)}
  } else throw new Error(`Unknown status ${status} for renderer ${path}`)
  const previous = renderers.get(path)
  if (previous && JSON.stringify(previous) !== JSON.stringify(entry)) throw new Error(`Conflicting copies of the renderer ${path}`)
  renderers.set(path, entry)
  return path
}
