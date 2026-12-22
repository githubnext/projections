// What the artifact command publishes and removes, from the compare command's index and the pull request's artifacts:
// pure, so its rules are tested without GitHub. No dependencies.
import {projectionId} from '../lib.mjs'
import {artifactIdSeparator, artifactNoun, maxArtifactName, maxArtifactSuffix, prArtifactPath} from './lib.mjs'

/** The REST API version the pull request artifact endpoints need. */
export const artifactsApiVersion = '2026-03-10'
/**
 * The prefix of the names this command gave artifacts before they were named after their projections' titles,
 * `<prefix>.<id>`: it removes its own as their projections' new artifacts replace them.
 */
export const artifactNamePrefix = /^[A-Za-z0-9][\w .-]{0,99}$/u
/**
 * An artifact name GitHub accepts: letters, numbers, combining marks, spaces, `.`, `-` and `_`, starting with a letter
 * or number and ending with a letter, number or combining mark. Its length is checked on its own (maxArtifactName).
 */
const artifactName = /^[\p{L}\p{N}](?:[\p{L}\p{N}\p{M} ._-]*[\p{L}\p{N}\p{M}])?$/u
/** A run of characters an artifact name can't hold. */
const disallowed = /[^\p{L}\p{N}\p{M} ._-]+/gu
/** What can't start a name, and what can't end one. */
const unstartable = /^[^\p{L}\p{N}]+/u
const unendable = /[^\p{L}\p{N}\p{M}]+$/u
/** A title that already ends with the noun, as a word of its own in any case: `Code Projection`. */
const endsWithNoun = new RegExp(`(?:^|[ ._-])${artifactNoun}$`, 'iu')

/** Whether the artifact command's `suffix` can end an artifact's name: empty, or a short name of its own. */
export function validArtifactSuffix(suffix) {
  return suffix === '' || (suffix.length <= maxArtifactSuffix && artifactName.test(suffix))
}

/** `text` with only the characters an artifact name can hold, starting and ending where a name can. */
function nameText(text) {
  const cleaned = text.normalize('NFC').replaceAll(disallowed, ' ').replaceAll(/ {2,}/gu, ' ')
  return cleaned.replace(unstartable, '').replace(unendable, '')
}

/**
 * The name of the artifact of projection `id` titled `title`: `<title> projection`, then the configuration's `suffix`,
 * then, to tell it from another projection whose title gives the same name, ` - <id>` (`disambiguate`). The title loses
 * the characters GitHub doesn't allow, is the ID when nothing is left of it, keeps a closing "projection" of its own
 * rather than doubling it, and is shortened, at a word where it can be, to fit GitHub's length limit. Undefined when no
 * name GitHub accepts is left, as when `id` ends with a `-`.
 */
export function titledArtifactName(title, id, {suffix = '', disambiguate = false} = {}) {
  const label = nameText(typeof title === 'string' ? title : '') || nameText(id)
  const noun = endsWithNoun.test(label) ? '' : ` ${artifactNoun}`
  const tail = [noun, suffix && ` ${suffix}`, disambiguate ? `${artifactIdSeparator}${id}` : ''].join('')
  const room = maxArtifactName - tail.length
  const name = `${fitted(label, room)}${tail}`
  return artifactName.test(name) && name.length <= maxArtifactName ? name : undefined
}

/** `label` cut to `room` characters, at the last space when it would otherwise end within a word. */
function fitted(label, room) {
  if (label.length <= room) return label
  const cut = label.slice(0, room)
  const space = cut.lastIndexOf(' ')
  const midWord = /[\p{L}\p{N}\p{M}]/u.test(label[room])
  return (midWord && space > 0 ? cut.slice(0, space) : cut).replace(unendable, '')
}

/**
 * The artifacts to publish and remove for a comparison the pull request's head still is (the caller checks), with its
 * base compared (`index.base.missing` unset).
 *
 * - Each projection with a page (`prArtifact`) is published under its title (titledArtifactName): `Code breakdown
 *   projection`. When two projections' titles give the same name, ignoring case, both add their IDs.
 * - An artifact is ours only when `creator` published it and its name is exactly one this command gives a projection
 *   the index lists: from its head's title or its base's (`baseTitle`), with its ID or without, or the name it had
 *   before, `<prefix>.<id>`. Every other artifact, a person's, another workflow's, another configuration's or one for a
 *   projection the index doesn't list, is never touched.
 * - Ours is removed when every projection whose name it is was compared and is unchanged (`prune`), or, once its
 *   projection's artifact is published under its new name, when it's that projection's old name: a renamed title or
 *   the name it had before (`replaces`, which the caller removes only after publishing). Any other projection keeps its
 *   artifact: one that still affects the pull request but has no page this time (its page failed, or it wasn't
 *   drawn), and one that wasn't compared (it failed, or either side wasn't extracted). A failed or partial comparison
 *   is never taken for one that found nothing. A name any projection is published under is never removed.
 * @param {any} index The compare command's index (checkIndex).
 * @param {{name: string, number: number, creator?: {login?: string}}[]} existing The pull request's artifacts.
 * @param {{prefix: string, suffix?: string, creator: string}} options
 */
export function artifactPlan(index, existing, {prefix, suffix = '', creator}) {
  const fold = name => name.toLowerCase()
  const named = (title, id, disambiguate) => titledArtifactName(title, id, {suffix, disambiguate})
  // How many projections each name stands for, by their current titles: a name shared is disambiguated.
  const shared = new Map()
  for (const projection of index.projections) {
    const name = named(projection.title, projection.id, false)
    if (name) shared.set(fold(name), (shared.get(fold(name)) ?? 0) + 1)
  }
  const nameOf = projection => {
    const plain = named(projection.title, projection.id, false)
    if (plain && shared.get(fold(plain)) === 1) return plain
    return named(projection.title, projection.id, true)
  }

  const skipped = []
  const publish = []
  const taken = new Set()
  for (const projection of index.projections) {
    if (!projection.prArtifact) continue
    const name = nameOf(projection)
    if (!name || taken.has(fold(name)) || projection.prArtifact.path !== prArtifactPath(projection.id)) {
      skipped.push(`${projection.id} can't be named as an artifact${name ? ` (${name})` : ''}; it isn't published`)
      continue
    }
    taken.add(fold(name))
    const {path, sha256} = projection.prArtifact
    publish.push({id: projection.id, name, path, sha256, replaces: []})
  }

  // Each name this command could have given a listed projection, with the projections it stands for.
  const claims = new Map()
  const claim = (name, id) => {
    if (name) claims.set(name, new Set([...(claims.get(name) ?? []), id]))
  }
  for (const projection of index.projections) {
    for (const title of [projection.title, projection.baseTitle]) {
      claim(named(title, projection.id, false), projection.id)
      claim(named(title, projection.id, true), projection.id)
    }
    claim(`${prefix}.${projection.id}`, projection.id)
  }
  const unchanged = new Set(index.projections.filter(projection => projection.status === 'unchanged').map(projection => projection.id))
  const published = new Map(publish.map(item => [item.id, item]))
  const prune = []
  for (const artifact of existing) {
    if (artifact.creator?.login !== creator || taken.has(fold(artifact.name))) continue
    const ids = [...(claims.get(artifact.name) ?? [])].toSorted()
    if (!ids.length) continue
    const changing = ids.filter(id => !unchanged.has(id))
    const stale = {name: artifact.name, number: artifact.number}
    if (!changing.length) prune.push({id: ids[0], ...stale})
    else if (changing.length === 1 && published.has(changing[0])) published.get(changing[0]).replaces.push(stale)
  }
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
