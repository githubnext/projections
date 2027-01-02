// A card and its links are drawn at one depth: while cards overlap, nothing of a link shows through a card drawn over
// the link's own card, and every visible end of a link sits on its own card's edge
// (docs/guides/renderer-kit-scope-switches.md#a-card-and-its-links-share-one-depth).

import type {DepthCard, DepthFrame, DepthMark, DepthPoint, DepthRect} from './depth-read.js'

export type {DepthFrame} from './depth-read.js'

/**
 * One way a frame draws a link at another depth from its card (`measureDepth`):
 *
 * - `through`: a visible stretch of the link (`part`: its `line`, `head` or `origin`) shows over card `over`, which is
 *   drawn over the link's own card `under`: inside the overlap of the two, or where `over` is drawn over all its own
 *   cards. A line's own cards are both its ends; a head's is the card it points at, an origin's the card it leaves.
 * - `end`: the link's visible `end` (its `from` end, or its `to` end) isn't on its own card's edge, `distance` CSS px off it.
 */
export type DepthIssue =
  | {kind: 'through'; link: string; part: 'line' | 'head' | 'origin'; over: string; under: string; at: DepthPoint}
  | {kind: 'end'; link: string; end: 'from' | 'to'; card: string; distance: number; at: DepthPoint}

/** A point rounded to whole CSS px, for a report. */
const rounded = ([x, y]: DepthPoint): DepthPoint => [Math.round(x), Math.round(y)]

/**
 * Every way a frame breaks the depth rule (`DepthIssue`), judged from what `readDepth` read of it in the renderer's
 * document: `measureDepth(await root.evaluate(readDepth))`, in the paint order it reads. A card counts as drawn where it
 * is at least half opaque, a link where it is more than a fifth. A line masked out inside the cards it tucks under is
 * hidden there.
 */
export function measureDepth(frame: DepthFrame): DepthIssue[] {
  /** CSS px a point is kept inside a card's face to be inside it: its border, and rounding. */
  const inset = 1.5
  /** CSS px a link's end may lie off its card's edge: the arrowhead's tip stops short of the border it touches. */
  const onEdge = 3
  /** Least opacity at which a card hides what is drawn under it, and at which a link is seen. */
  const [solid, seen] = [0.5, 0.2]
  const solidCards = frame.cards.filter(card => card.opacity >= solid)
  const byId = new Map(frame.cards.map(card => [card.id, card]))
  const inside = (rect: DepthRect, [x, y]: DepthPoint) =>
    x > rect.left + inset && x < rect.right - inset && y > rect.top + inset && y < rect.bottom - inset
  const topmost = (cards: DepthCard[]) => cards.reduce((top, card) => (card.order > top.order ? card : top))
  const issues = new Map<string, DepthIssue>()
  for (const link of frame.links) {
    if (link.opacity <= seen) continue
    const tucked = new Set(link.tucked)
    // Whether a point of a mark is hidden: a card drawn over the mark covers it, or the line is tucked under the card.
    const hidden = (mark: DepthMark, point: DepthPoint) =>
      solidCards.some(card => (card.order > mark.order || (mark.line && tucked.has(card.id))) && inside(card.rect, point))
    for (const part of link.parts) {
      if (part.opacity <= seen) continue
      // A line belongs to both its cards, a head to the card it points at and an origin to the card it leaves.
      const own = [...(part.part === 'head' ? [] : [link.from]), ...(part.part === 'origin' ? [] : [link.to])]
        .map(id => byId.get(id))
        .filter(card => card !== undefined)
      if (!own.length) continue
      for (const point of part.points) {
        const under = solidCards.filter(card => inside(card.rect, point))
        if (!under.length || hidden(part, point)) continue
        const over = topmost(under)
        // It shows through `over` where all its own cards are drawn under it, or inside one of them that `over` covers.
        const covered = under.find(card => own.includes(card) && card.order < over.order)
        if (own.includes(over) || (!covered && own.some(card => card.order > over.order))) continue
        const mine = covered ?? topmost(own)
        const key = `through ${link.name} ${part.part} ${over.id} ${mine.id}`
        if (!issues.has(key)) {
          issues.set(key, {kind: 'through', link: link.name, part: part.part, over: over.id, under: mine.id, at: rounded(point)})
        }
      }
    }
    for (const end of link.ends) {
      const card = byId.get(end.card)
      // An end on a block's tray, or on a card not drawn, has no card face of its own to sit on.
      if (!card || card.opacity <= seen || end.block || end.opacity <= seen || hidden(end, end.point)) continue
      const distance = offEdge(card.rect, end.point)
      const key = `end ${link.name} ${end.end}`
      if (distance <= onEdge || issues.has(key)) continue
      issues.set(key, {
        kind: 'end',
        link: link.name,
        end: end.end,
        card: card.id,
        distance: Math.round(distance * 10) / 10,
        at: rounded(end.point),
      })
    }
  }
  return [...issues.values()]
}

/** How far a point is from a box's edge, inside or out. */
function offEdge(rect: DepthRect, [x, y]: DepthPoint): number {
  const dx = Math.max(rect.left - x, 0, x - rect.right)
  const dy = Math.max(rect.top - y, 0, y - rect.bottom)
  if (dx || dy) return Math.hypot(dx, dy)
  return Math.min(x - rect.left, rect.right - x, y - rect.top, rect.bottom - y)
}

/** A depth issue in words, for a failure: what shows where, or which end is off its card. */
export function depthLine(issue: DepthIssue): string {
  if (issue.kind === 'through') {
    return `${issue.link}'s ${issue.part} shows through ${issue.over}, drawn over its own card ${issue.under}, at ${issue.at.join(',')}`
  }
  return `${issue.link}'s ${issue.end} end is ${issue.distance}px off its card ${issue.card}'s edge, at ${issue.at.join(',')}`
}

/** What an issue is, whatever the frame: the same link, part or end, and cards. */
export function depthKey(issue: DepthIssue): string {
  if (issue.kind === 'through') return `${issue.link}'s ${issue.part} shows through ${issue.over}, drawn over its own card ${issue.under}`
  return `${issue.link}'s ${issue.end} end is off its card ${issue.card}'s edge`
}
