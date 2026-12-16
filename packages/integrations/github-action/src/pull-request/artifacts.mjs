// What the artifact command publishes and removes, from the compare command's index and the pull request's artifacts:
// pure, so its rules are tested without GitHub. No dependencies.
import {projectionId} from '../lib.mjs'
import {prArtifactPath} from './lib.mjs'

/** The REST API version the pull request artifact endpoints need. */
export const artifactsApiVersion = '2026-03-10'
/** A prefix an artifact name may start with: GitHub's name rules, letters, numbers, `.`, `-`, `_` and spaces. */
export const artifactNamePrefix = /^[A-Za-z0-9][\w .-]{0,99}$/u
/** An artifact name GitHub accepts: it starts with a letter or number and ends with one, 231 characters at most. */
const artifactName = /^[A-Za-z0-9][\w .-]{0,229}[A-Za-z0-9]$/u

/**
 * The artifacts to publish and remove for a comparison the pull request's head still is (the caller checks), with its
 * base compared (`index.base.missing` unset).
 *
 * - Each projection with a page (`prArtifact`) is published as `<prefix>.<id>`.
 * - An artifact is removed only when it is ours, `creator`'s with a `<prefix>.` name, and the index lists its projection
 *   as compared and unchanged. Any other projection keeps its artifact: one that still affects the pull request but has
 *   no page this time (its page failed, or it wasn't drawn), and one that wasn't compared (it failed, or either side
 *   wasn't extracted). A failed or partial comparison is never taken for one that found nothing. Nor is a name the index doesn't list, which may be another configuration's whose prefix starts
 *   with this one. Every other artifact, a person's or another workflow's, is never touched.
 * @param {any} index The compare command's index (checkIndex).
 * @param {{name: string, number: number, creator?: {login?: string}}[]} existing The pull request's artifacts.
 * @param {{prefix: string, creator: string}} options
 */
export function artifactPlan(index, existing, {prefix, creator}) {
  const skipped = []
  const publish = []
  for (const projection of index.projections) {
    if (!projection.prArtifact) continue
    const name = `${prefix}.${projection.id}`
    if (!artifactName.test(name) || projection.prArtifact.path !== prArtifactPath(projection.id)) {
      skipped.push(`${projection.id} can't be named as an artifact (${name}); it isn't published`)
      continue
    }
    publish.push({id: projection.id, name, path: projection.prArtifact.path, sha256: projection.prArtifact.sha256})
  }
  const listed = new Map(index.projections.map(projection => [projection.id, projection]))
  const prune = existing.flatMap(artifact => {
    if (artifact.creator?.login !== creator || !artifact.name.startsWith(`${prefix}.`)) return []
    const id = artifact.name.slice(prefix.length + 1)
    const projection = listed.get(id)
    if (projection?.status !== 'unchanged') return []
    return [{id, name: artifact.name, number: artifact.number}]
  })
  return {publish, prune, skipped}
}

/** Whether a projection of the compare command's index lists a pull request artifact page that isn't well formed. */
export function invalidPrArtifact(projection) {
  if (projection.prArtifact === undefined) return false
  return projection.prArtifact?.path !== prArtifactPath(projection.id) || !/^[0-9a-f]{64}$/u.test(projection.prArtifact?.sha256 ?? '')
}

/**
 * The artifact command's `artifacts` output as links by projection ID, keeping only entries that point into this pull
 * request's Artifacts tab: it comes from another step, and the comment prints the URLs. Empty, there are none; text
 * that isn't that output is an error, as the workflow passed the comment something else.
 * @returns {Record<string, string> | undefined}
 */
export function prArtifactLinks(text, {server, repository, number}) {
  if (!text) return undefined
  const value = JSON.parse(text)
  if (!Array.isArray(value)) throw new TypeError("pr-artifacts isn't the artifact command's artifacts output: a JSON array")
  const base = `${server}/${repository}/pull/${number}/artifacts/`
  const links = Object.create(null)
  for (const item of value) {
    if (!projectionId.test(item?.id ?? '') || !Number.isSafeInteger(item.number) || item.number < 1) continue
    if (item.url !== `${base}${item.number}`) continue
    links[item.id] = item.url
  }
  return links
}
