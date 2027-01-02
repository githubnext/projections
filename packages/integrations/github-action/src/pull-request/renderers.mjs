// The base's custom renderers in a pull request's comparison (compare/action.yml): which may draw, staged by
// resolve.mjs from the base artifact, and which draws each projection, with what the comment says about it. Only the
// base branch's push run supplies a renderer (docs/design/renderers-from-source.md), and not one from before Projections
// 0.17 that ran without trust: true.
import {mkdirSync, readFileSync, statSync, writeFileSync} from 'node:fs'
import path from 'node:path'
import {artifactContract} from '../artifact-contract.generated.mjs'
import {rendererCopy} from '../artifact.mjs'
import {sha256} from '../lib.mjs'

/** Where resolve.mjs stages the base's custom renderers as bundle directories, for render.mjs. */
export const renderersDirectory = 'renderers'
/** The manifest version from which an artifact carries its custom renderers. */
const renderersSince = artifactContract.renderer.since

/** The renderer file kinds an artifact carries, each under its own prefix. */
const rendererKinds = Object.keys(artifactContract.renderer.files)

/**
 * Checks an archive's renderer files (`files`, by archive name) against its `manifest`, as checkComparators does its
 * comparators: every listed file is there with the SHA-256 and size listed, within the contract's limit for its kind,
 * and nothing else is under `renderers/`, `notices/` or `runtimes/`. Throws on the first problem, rejecting the
 * artifact. Both archives are checked, though only the base's renderers ever draw.
 */
export function checkRenderers(manifest, files) {
  const copies = new Set()
  const listed = (kind, file) => {
    const {maxBytes} = artifactContract.renderer.files[kind]
    if (typeof file?.sha256 !== 'string' || !/^[0-9a-f]{64}$/u.test(file.sha256) || !Number.isSafeInteger(file.bytes)) {
      throw new Error(`Invalid renderer ${kind} entry`)
    }
    const copy = rendererCopy(kind, file.sha256)
    const bytes = files.get(copy)
    if (!bytes || bytes.length !== file.bytes || bytes.length > maxBytes || sha256(bytes) !== file.sha256) {
      throw new Error(`Renderer ${kind} ${copy} doesn't match its manifest`)
    }
    copies.add(copy)
  }
  if (manifest.version >= renderersSince) {
    if (!Array.isArray(manifest.renderers) || !Array.isArray(manifest.runtimes ?? [])) throw new TypeError('Invalid renderer list')
    for (const runtime of manifest.runtimes ?? []) listed('runtime', runtime)
    for (const entry of manifest.renderers) {
      for (const kind of rendererKinds) {
        if (kind !== 'runtime' && entry?.[kind] !== undefined) listed(kind, entry[kind])
      }
    }
  }
  const prefixes = [...new Set(rendererKinds.map(kind => artifactContract.renderer.files[kind].prefix))]
  for (const name of files.keys()) {
    if (prefixes.some(prefix => name.toLowerCase().startsWith(prefix)) && !copies.has(name)) {
      throw new Error(`Unlisted renderer file ${name}`)
    }
  }
}

/** Whether one renderer `entry` of the base `manifest` may draw, else why not (`rendererStates`). */
function rendererState(manifest, entry, enabled) {
  if (entry.status !== 'built') return {problem: entry.diagnostics?.[0]?.message ?? "it wasn't built"}
  if (!enabled) return {off: true}
  if (manifest.subject?.kind !== 'push') return {problem: "the base was projected by a pull request's run, not the base branch's push run"}
  // An Action from before 0.17 records `trust: false` for a run without trust: true; since then it's always true.
  if (manifest.trust !== true) return {untrusted: true}
  if (!entry.document) return {problem: "it was built against shared runtimes, which this comparison doesn't compose yet"}
  return {draw: true}
}

/**
 * Whether each custom renderer the base artifact lists may draw the comparison, by its repository path: `draw` when it
 * may, else why not (`off`, `untrusted` or a `problem`), with its `title` and the digest of its sources (`inputs`).
 * Only the base branch's push run supplies a renderer: it's code a maintainer merged, and nothing from the pull
 * request's run ever draws (docs/design/renderers-from-source.md). A run from before Projections 0.17 without
 * `trust: true` (its manifest's `trust` is false) supplies none.
 * `enabled` is the custom-renderers input.
 */
export function rendererStates(manifest, enabled) {
  const states = {}
  if (!manifest || !(manifest.version >= renderersSince)) return states
  for (const entry of manifest.renderers ?? []) {
    const known = {
      ...(typeof entry.inputs === 'string' ? {inputs: entry.inputs} : {}),
      ...(typeof entry.manifest?.title === 'string' ? {title: entry.manifest.title} : {}),
      ...(Array.isArray(entry.manifest?.accepts) ? {accepts: entry.manifest.accepts} : {}),
    }
    states[entry.path] = {...known, ...rendererState(manifest, entry, enabled)}
  }
  return states
}

/** The extractions (each `{schema, vocabularies}`) of the saved documents at `files` there are, read with `read`. */
export function savedExtractions(files, read) {
  return files
    .filter(Boolean)
    .map(file => read(file)?.extraction)
    .filter(extraction => typeof extraction?.schema === 'string')
}

/** Whether a renderer that declares `accepts` (its manifest's) presents `extraction` (`{schema, vocabularies}`). */
function accepted(accepts, extraction) {
  if (!accepts) return true
  return accepts.some(
    item =>
      item.schema === extraction.schema && (item.vocabulary === undefined || (extraction.vocabularies ?? []).includes(item.vocabulary)),
  )
}

/**
 * Which renderer draws a projection's images and pages, and what its comment notes say about it: the base's renderer,
 * staged in `directory`, when its state lets it draw (`rendererStates`) and it accepts every extraction it would draw
 * (`extractions`, each `{schema, vocabularies}`), else the built-in renderer for the schema, with why. `base` and `head`
 * are the projection's manifest entries, `heads` the head artifact's renderers by path (their `inputs`) and `revision`
 * the base commit. `change` is the note that the pull request changes or adds the renderer, when it does, which the
 * comment shows even when nothing is drawn, and whether or not the base's renderer may draw.
 */
export function rendererChoice({base, head, states = {}, heads = {}, revision, extractions = []}) {
  const basePath = base?.renderer
  const headPath = head?.renderer
  if (!basePath) {
    if (!headPath) return {notes: []}
    const change = `This pull request adds the custom renderer ${headPath}; the built-in renderer draws it until it's merged.`
    return {notes: [change], change}
  }
  const state = states[basePath]
  // Whether the pull request changes the renderer, whatever the base's renderer may draw: its path, or its sources.
  const changed =
    Boolean(headPath) &&
    (headPath !== basePath || Boolean(heads[headPath]?.inputs && state?.inputs && heads[headPath].inputs !== state.inputs))
  const change = changed
    ? `This pull request changes the renderer ${headPath}; its changes draw once it's merged (projections compare shows them locally).`
    : undefined
  const withChange = choice => (change ? {...choice, notes: [...choice.notes, change], change} : choice)
  const named = state?.title ?? basePath
  if (!state || state.off) return withChange({notes: []})
  if (state.problem) {
    return withChange({notes: [`The base's renderer ${named} didn't draw, so the built-in renderer does: ${state.problem}`]})
  }
  if (state.untrusted) {
    return withChange({
      notes: [
        `The base branch's push run predates Projections 0.17 and didn't set trust: true, so the built-in renderer draws in place of the repository's renderer ${named}.`,
      ],
    })
  }
  if (!state.directory) return withChange({notes: []})
  const refused = extractions.find(extraction => !accepted(state.accepts, extraction))
  if (refused) {
    return withChange({
      notes: [
        `The base's renderer ${named} doesn't present ${refused.schema}${refused.vocabularies?.length ? ` with ${refused.vocabularies.join(', ')}` : ''}, so the built-in renderer draws.`,
      ],
    })
  }
  return withChange({
    directory: state.directory,
    title: named,
    notes: [`Drawn by this repository's renderer, ${named}, as merged at ${revision.slice(0, 7)}.`],
  })
}

/**
 * The choice that draws when the comparison's CLI, Projections `cli`, refused the base's renderer (`--renderer-bundle`),
 * as one from before custom renderers in pull requests does: a choice of the base's renderer becomes the built-in
 * renderer, which its note says, with the pull request's change to the renderer noted all the same; any other choice
 * stays as it is.
 */
export function builtInInstead(choice, cli) {
  if (!choice.directory) return choice
  const note = `The built-in renderer draws in place of the repository's renderer ${choice.title}: Projections ${cli}, which this comparison used, can't draw a repository's renderer.`
  return {notes: [note, ...(choice.change ? [choice.change] : [])], change: choice.change}
}
/**
 * The base's custom renderers that may draw (`rendererStates`), staged as bundle directories (index.html, renderer.json
 * and their notices) from the base artifact's files, each checked against the SHA-256 and size its manifest lists: a
 * file that doesn't match leaves the built-in renderer drawing, saying so. `inputs` is the directory render.mjs reads,
 * the base artifact under its `base/`; `enabled` the custom-renderers input.
 */
export function stageRenderers(manifest, inputs, enabled) {
  const states = rendererStates(manifest, enabled)
  for (const [index, entry] of (manifest?.renderers ?? []).entries()) {
    const state = states[entry.path]
    if (!state?.draw) {
      continue
    }
    delete state.draw
    const read = (kind, file) => {
      const location = path.join(inputs, 'base', rendererCopy(kind, file.sha256))
      // The manifest's size is checked against the contract's before reading, and the file's against both.
      const maximum = artifactContract.renderer.files[kind].maxBytes
      if (!(file.bytes <= maximum) || statSync(location).size !== file.bytes) {
        throw new Error(`its ${kind} is larger than the ${maximum} bytes an artifact may carry, or than its manifest says`)
      }
      const bytes = readFileSync(location)
      if (sha256(bytes) !== file.sha256 || bytes.length !== file.bytes) {
        throw new Error(`its ${kind} doesn't match the base artifact's manifest`)
      }
      return bytes
    }
    try {
      const files = {
        'index.html': read('document', entry.document),
        'renderer.json': Buffer.from(JSON.stringify(entry.manifest)),
        ...(entry.notices ? {'THIRD_PARTY_NOTICES.txt': read('notices', entry.notices)} : {}),
      }
      const directory = path.join(renderersDirectory, String(index))
      mkdirSync(path.join(inputs, directory), {recursive: true})
      for (const [name, bytes] of Object.entries(files)) writeFileSync(path.join(inputs, directory, name), bytes)
      state.directory = directory
    } catch (error) {
      state.problem = error instanceof Error && error.code !== 'ENOENT' ? error.message : "its files aren't in the base artifact"
    }
  }
  return states
}
