// What the artifact command publishes and removes, from the compare command's index and the pull request's artifacts:
// pure, so its rules are tested without GitHub. No dependencies.
import {markdownText, projectionId} from '../lib.mjs'
import {artifactIdSeparator, artifactNoun, maxArtifactName, maxArtifactSuffix, maxUnpublishedText, prArtifactPath} from './lib.mjs'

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
/** The noun as every name this command gives has it, a word that ends the name or comes before a space. */
const givenNoun = new RegExp(`(?:^|[ ._-])${artifactNoun}(?: |$)`, 'iu')
/** Separators in a title, which only ever come before an ID in a name. */
const separators = / (?:- )+/gu

/** The noun anywhere in a suffix, in any case. */
const nounWithin = new RegExp(artifactNoun, 'iu')

/**
 * Whether the artifact command's `suffix` can end an artifact's name: empty, or a short name of its own without the
 * noun or the ID's separator, so no configuration's names can be another's: read from its end, a name is
 * `… projection`, then the suffix, then ` - <id>` when it has one.
 */
export function validArtifactSuffix(suffix) {
  if (suffix === '') return true
  const own = !nounWithin.test(suffix) && !suffix.includes(artifactIdSeparator)
  return own && suffix.length <= maxArtifactSuffix && artifactName.test(suffix)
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
  // The title's own closing noun is kept whole with the rest of the tail; only what comes before it is shortened. Read
  // from its end, a name is then unambiguous: the noun, the suffix (which has neither), then ` - <id>` when it has one.
  const own = endsWithNoun.exec(label)
  const noun = own?.[0] ?? ` ${artifactNoun}`
  const body = nameText(label.slice(0, own?.index ?? label.length).replaceAll(separators, ' '))
  const tail = [noun, suffix && ` ${suffix}`, disambiguate ? `${artifactIdSeparator}${id}` : ''].join('')
  const room = maxArtifactName - tail.length
  const name = `${fitted(body, room)}${tail}`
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
 *   projection`. When another projection could have the same name, ignoring case (two share a title, or one was
 *   renamed from it), it adds its ID; when even that name could be another's, it isn't published.
 * - An artifact is ours only when `creator` published it and its name is exactly one this command gives a projection
 *   the index lists: from its head's title or its base's (`baseTitle`), with its ID or without, or the name it had
 *   before, `<prefix>.<id>`. Every other artifact, a person's, another workflow's, another configuration's or one for a
 *   projection the index doesn't list, is never touched.
 * - Ours is removed when every projection whose name it could be was compared and is unchanged (`prune`), or when
 *   it's an old name of those that still change (a renamed title, or the name they had before) and each of them is
 *   published under its new name (`retire`, which the caller removes only once every projection in its `after` is
 *   published). Any other projection keeps its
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
  // Each name this command could have given a listed projection, with the projections it stands for: from its title
  // (its ID when it has none), from its base's when that differs, and the name it had before.
  const claims = new Map()
  const claimed = new Map()
  const claim = (name, id) => {
    if (!name) return
    claims.set(name, new Set([...(claims.get(name) ?? []), id]))
    claimed.set(fold(name), new Set([...(claimed.get(fold(name)) ?? []), id]))
  }
  for (const projection of index.projections) {
    const titles = projection.baseTitle === undefined ? [projection.title] : [projection.title, projection.baseTitle]
    for (const title of titles) {
      claim(named(title, projection.id, false), projection.id)
      claim(named(title, projection.id, true), projection.id)
    }
    // An old name that reads as a new one could be another configuration's.
    const old = `${prefix}.${projection.id}`
    if (!givenNoun.test(old)) claim(old, projection.id)
  }
  // A name any other projection could have, ignoring case, is never published over: its artifact may be that one's.
  const free = (name, id) => Boolean(name) && [...(claimed.get(fold(name)) ?? [])].every(other => other === id)

  const skipped = []
  const publish = []
  const taken = new Set()
  for (const projection of index.projections) {
    if (!projection.prArtifact) continue
    const plain = named(projection.title, projection.id, false)
    const name = free(plain, projection.id) ? plain : named(projection.title, projection.id, true)
    if (!free(name, projection.id) || taken.has(fold(name)) || projection.prArtifact.path !== prArtifactPath(projection.id)) {
      skipped.push(`${projection.id} can't be named as an artifact${name ? ` (${name})` : ''}; it isn't published`)
      continue
    }
    taken.add(fold(name))
    const {path, sha256} = projection.prArtifact
    publish.push({id: projection.id, name, path, sha256})
  }

  const unchanged = new Set(index.projections.filter(projection => projection.status === 'unchanged').map(projection => projection.id))
  const publishing = new Set(publish.map(item => item.id))
  const prune = []
  const retire = []
  for (const artifact of existing) {
    // Ours by its exact name; whose it could be, ignoring case, as GitHub may match it.
    if (artifact.creator?.login !== creator || taken.has(fold(artifact.name)) || !claims.has(artifact.name)) continue
    const owners = [...claimed.get(fold(artifact.name))].toSorted()
    const changing = owners.filter(id => !unchanged.has(id))
    const stale = {id: owners[0], name: artifact.name, number: artifact.number}
    if (!changing.length) prune.push(stale)
    else if (changing.every(id => publishing.has(id))) retire.push({...stale, after: changing})
  }
  return {publish, prune, retire, skipped}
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

/**
 * The artifact command's `unpublished` output as reasons by projection ID: why it couldn't publish each of those
 * projections' pages this time (GitHub refused one, or it was too large), for the comment to say so. Empty, there are
 * none; text that isn't that output is an error, as with prArtifactLinks.
 * @returns {Record<string, string> | undefined}
 */
export function unpublishedArtifacts(text) {
  if (!text) return undefined
  const value = JSON.parse(text)
  if (!Array.isArray(value)) {
    throw new TypeError("pr-artifacts-unpublished isn't the artifact command's unpublished output: a JSON array")
  }
  const reasons = Object.create(null)
  for (const item of value) {
    if (typeof item?.id === 'string' && !Object.hasOwn(reasons, item.id)) reasons[item.id] = item.reason
  }
  return unpublishedReasons(reasons)
}

/**
 * `reasons` (by projection ID) with only valid IDs and nonempty reasons, each shortened to maxUnpublishedText: as the
 * artifact command's output gives them, or as a comment recorded them (comparisonIdentity).
 * @returns {Record<string, string>}
 */
export function unpublishedReasons(reasons) {
  const kept = Object.create(null)
  if (!reasons || typeof reasons !== 'object' || Array.isArray(reasons)) return kept
  for (const [id, reason] of Object.entries(reasons)) {
    if (projectionId.test(id) && typeof reason === 'string' && reason.trim()) kept[id] = reason.trim().slice(0, maxUnpublishedText)
  }
  return kept
}

/**
 * The comment's line saying projection `id`'s pull request artifact couldn't be published this time, and why (`unpublished`,
 * the artifact command's reasons by ID), pointing to the run whose warning has the details; none when it was.
 */
export function unpublishedLine(unpublished, id, runUrl) {
  if (!unpublished || !Object.hasOwn(unpublished, id)) return []
  const reason = markdownText(String(unpublished[id]).slice(0, maxUnpublishedText))
  const where = runUrl ? ` See the warning in the [comparison run](${runUrl}).` : ''
  return ['', `This run couldn't publish it to the Artifacts tab: ${reason}.${where}`]
}
