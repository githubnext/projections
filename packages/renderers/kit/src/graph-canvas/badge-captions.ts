// A card's badges under their captions: their identity, and both revisions' badges in one list for the diff.
import type {CardBadge} from './badges.js'

const text = (badge: CardBadge): string => (typeof badge === 'string' ? badge : badge.text)
const tone = (badge: CardBadge) => (typeof badge === 'string' ? undefined : badge.tone)
const field = (badge: CardBadge) => (typeof badge === 'string' ? undefined : badge.field)

/** A card's badges by caption: those before any caption, then each caption's in turn, keyed by the caption's text. */
function captionSections(badges: readonly CardBadge[]): Map<string, CardBadge[]> {
  const sections = new Map<string, CardBadge[]>()
  let key = ''
  for (const badge of badges) {
    if (tone(badge) === 'caption') key = text(badge)
    sections.set(key, [...(sections.get(key) ?? []), badge])
  }
  return sections
}

/** Each badge's identity in a card: its caption's text and its own, so the same words under two captions stay apart. */
export function badgeKeys(badges: readonly CardBadge[]): string[] {
  let caption = ''
  return badges.map(badge => {
    if (tone(badge) === 'caption') caption = text(badge)
    return JSON.stringify([caption, text(badge)])
  })
}

/**
 * Both revisions' badges in one list: the after revision's, then those only the before revision has. Under captions,
 * each caption's badges are united alike, so a badge only the before revision has stays under its own caption, and a
 * caption only it has follows the after revision's. A note is context about its revision (`+6` more), so of a
 * revision's notes only the after revision's are drawn, unless it has no badges at all.
 */
export function unionBadges(before: readonly CardBadge[], after: readonly CardBadge[]): CardBadge[] {
  if (!after.length) return [...before]
  const [was, now] = [captionSections(before.filter(badge => tone(badge) !== 'note')), captionSections(after)]
  const united: CardBadge[] = []
  // Badges before any caption stay before every caption, whichever revision has them.
  for (const key of new Set(['', ...now.keys(), ...was.keys()])) {
    const [then, current] = [was.get(key) ?? [], now.get(key) ?? []]
    const seen = new Set(current.map(text))
    united.push(...current, ...then.filter(badge => !seen.has(text(badge))))
  }
  return united
}

/** How a badge changed in the diff: one only the after revision has is `added`, one only the before revision has `removed`. */
export type BadgeChange = 'added' | 'removed' | undefined

/**
 * A modified card's badges in the diff (`unionBadges`), and how each changed (`changes`, by index). A note is never
 * marked. Nor is a badge of one of the pair's `presentation` fields (`CardBadge.field`), whose differences are never a
 * change: of those, only the after revision's are drawn (none where it has none), so the diff shows the after
 * revision's values, as it does for a field that didn't change. A caption is kept from either revision, unmarked.
 */
export function diffBadges(
  before: readonly CardBadge[],
  after: readonly CardBadge[],
  presentation?: ReadonlySet<string>,
): {badges: CardBadge[]; changes: BadgeChange[]} {
  const quiet = (badge: CardBadge) => {
    const shown = field(badge)
    return shown !== undefined && presentation?.has(shown) === true
  }
  // A caption stays, so the badges under it keep their identity.
  const badges = unionBadges(
    before.filter(badge => !quiet(badge) || tone(badge) === 'caption'),
    after,
  )
  // A badge is its caption and its text: the same words under another caption are another badge.
  const was = new Set(badgeKeys(before)),
    now = new Set(badgeKeys(after))
  const keys = badgeKeys(badges)
  const changes = badges.map((badge, index): BadgeChange => {
    const key = keys[index] ?? ''
    if (tone(badge) === 'note' || quiet(badge)) {
      return undefined
    } else if (!was.has(key)) {
      return 'added'
    } else if (!now.has(key)) {
      return 'removed'
    } else {
      return undefined
    }
  })
  return {badges, changes}
}
