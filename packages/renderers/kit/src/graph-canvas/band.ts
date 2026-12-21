import type {Entity} from '@githubnext/projections-schemas'
import {isCardIconName, type CardIconName} from '../card-icons.js'
import {cardTextWidth, cardTextMetrics, cutText} from '../card-text.js'
import {pillMethod, svgMethodWidth} from '../card-method.js'
import {bandMetrics as m, svgMethodMetrics} from '../constants.js'

/** Glyph and display group for each outside-system category. */
export const systemCategories = {
  database: ['database', 'Data'],
  table: ['table', 'Data'],
  storage: ['hard-drive', 'Data'],
  cache: ['zap', 'Cache'],
  queue: ['layers', 'Queue'],
  http: ['globe', 'Web'],
  auth: ['key-round', 'Auth'],
  runtime: ['cpu', 'Runtime'],
  service: ['server', 'Service'],
} as const satisfies Record<string, readonly [CardIconName, string]>

const byCategory = new Map(Object.entries(systemCategories))

/** A named disc. Only bundled icons are drawn, never markup from an extraction. */
export interface GlyphDisc {
  /** System name, used for membership, the tooltip and the accessible label. */
  name: string
  /** Bundled glyph drawn in this disc. */
  icon: CardIconName | 'github'
  /** Discs with the same label share a stack and count. */
  group: string
}

/** Resolve an outside system's category and optional icon, falling back to a generic service. */
export function systemDisc(name: string, category: unknown, icon?: unknown): GlyphDisc {
  if (icon === 'github') return {name, icon, group: 'GitHub'}
  const match = typeof category === 'string' ? byCategory.get(category) : undefined
  const [glyph, group] = match ?? systemCategories.service
  return {name, group, icon: isCardIconName(icon) ? icon : glyph}
}

/** Default architecture glyphs for cards and their entry points, overridable by a definition. */
export const entryIcons = {
  handler: 'webhook',
  function: 'braces',
  flag: 'flag',
  'feature-flag': 'flag',
  middleware: 'shield',
  boundary: 'server',
  database: 'database',
  cache: 'zap',
  'web-service': 'globe',
  module: 'module',
  package: 'package',
  'app-host': 'host',
  route: 'route',
  api: 'globe',
  tool: 'wrench',
  command: 'square-terminal',
  event: 'zap',
  background: 'refresh-cw',
} as const satisfies Record<string, CardIconName>

const byKind = new Map(Object.entries(entryIcons))

/** The same kind gets the same glyph in headings and in the band. */
export function architectureIcon(kind: string, icons?: ReadonlyMap<string, string>): CardIconName | undefined {
  const override = icons?.get(kind)
  return isCardIconName(override) ? override : byKind.get(kind)
}

/** A band row's item. */
export interface CardBandItem {
  /** Its name, an identifier: what the row compares by, and shows. */
  name: string
  /** A muted word after it, such as its kind (`route`). */
  note?: string
  /** The glyph that leads its row in place of the row's own, when it is the item the row shows. */
  icon?: CardIconName
  /** The request method its name leads with (`GET` of `GET /api/orders/{id}`), drawn as a pill before the rest (`SvgHttpMethod`). */
  method?: string
}

/** A band row: a group of named discs, or ordered identifiers with optional notes and glyphs. Supply the complete set on each side. */
export type CardBandRow = {label: string; icon: CardIconName} & (
  | {discs: readonly GlyphDisc[]; empty: string}
  | {items: readonly CardBandItem[]; more?: {singular: string; plural: string}}
)

/** A graph card's recessed section, between its ordinary content and status footer. */
export type CardBand = (entity: Entity) => readonly CardBandRow[]

type Mark = 'added' | 'removed' | undefined
interface Part {
  text: string
  details?: string
  mark?: Mark
  note?: boolean
  discs?: (GlyphDisc & {mark: Mark})[]
  /** The request method the text follows, drawn as a pill before it. */
  method?: string
}

/** An item's name without the request method its pill draws (`pillMethod`); a method that stays text stays in it. */
function withoutMethod(item: CardBandItem): string {
  const method = pillMethod(item.method)
  return method !== undefined && item.name.startsWith(`${method} `) ? item.name.slice(method.length + 1) : item.name
}

/** Compare membership before picking a representative or breaking a group across lines. */
function members<T extends {name: string}>(before: readonly T[], after: readonly T[], compare: boolean) {
  const was = new Set(before.map(item => item.name))
  const now = new Set(after.map(item => item.name))
  const current = after.map(item => ({...item, mark: compare && !was.has(item.name) ? ('added' as const) : undefined}))
  const removed = before.filter(item => !now.has(item.name)).map(item => ({...item, mark: compare ? ('removed' as const) : undefined}))
  return [...current, ...removed]
}

function rowContent(
  row: CardBandRow,
  prior: CardBandRow | undefined,
  compare: boolean,
  locale?: string,
): {icon: CardIconName; parts: Part[]} {
  const {icon} = row
  if ('discs' in row) {
    const discs = members(prior && 'discs' in prior ? prior.discs : [], row.discs, compare)
    const groups = new Map<string, typeof discs>()
    for (const disc of discs) {
      const group = groups.get(disc.group)
      if (group) group.push(disc)
      else groups.set(disc.group, [disc])
    }
    const parts: Part[] = []
    for (const [group, stack] of groups) {
      const count = stack.filter(disc => disc.mark !== 'removed').length
      const old = stack.filter(disc => disc.mark !== 'added').length
      const mark = stack.every(disc => disc.mark === stack[0]?.mark) ? stack[0]?.mark : undefined
      let text = group
      if (old && count && old !== count) text += ` ×${old.toLocaleString(locale)} → ${count.toLocaleString(locale)}`
      else if ((count || old) > 1) text += ` ×${(count || old).toLocaleString(locale)}`
      parts.push({text, discs: stack, mark})
    }
    if (!row.discs.length) parts.push({text: row.empty, note: true})
    return {icon, parts}
  }
  const items = members(prior && 'items' in prior ? prior.items : [], row.items, compare)
  const first = (row.more && items.find(item => item.mark)) ?? items[0]
  if (!first) return {icon, parts: []}
  const details = items.map(item => [item.mark, item.name].filter(Boolean).join(' ')).join(', ')
  const pilled = first.method !== undefined && withoutMethod(first) !== first.name
  const parts: Part[] = [{text: withoutMethod(first), mark: first.mark, details, ...(pilled ? {method: first.method} : {})}]
  const rest = row.items.length - Number(first.mark !== 'removed')
  const notes = [first.note]
  if (rest > 0) {
    const word = row.more && (rest === 1 ? row.more.singular : row.more.plural)
    notes.push(`+${rest.toLocaleString(locale)}${word ? ` more ${word}` : ''}`)
  }
  if (notes.some(Boolean)) parts.push({text: notes.filter(Boolean).join(' '), note: true})
  return {icon: first.icon ?? icon, parts}
}

/**
 * A part as its row draws it: with its method's pill where the pill leaves its text some room
 * (`svgMethodMetrics.pathLeast`), else with its method as part of its text.
 */
function pilledPart(part: Part, room: number, scale: number): Part {
  if (part.method === undefined) return part
  const pill = svgMethodWidth(part.method, scale) + svgMethodMetrics.gap
  if (room - pill >= svgMethodMetrics.pathLeast * cardTextWidth('x', 'mono', scale)) return part
  const {method, ...rest} = part
  return {...rest, text: `${method} ${part.text}`}
}

/** Lay out complete bands for a diff or one revision. Each line reserves the same leading icon column. */
export function layoutBand(
  before: readonly CardBandRow[],
  after: readonly CardBandRow[],
  width: number,
  scale: number,
  compare: boolean,
  locale?: string,
) {
  const room = width - 2 * cardTextMetrics.inset - m.leading
  const rows = [...after]
  for (const old of before) {
    if (!after.some(row => row.label === old.label)) {
      if (!compare) rows.push(old)
      else if ('items' in old) rows.push({...old, items: []})
      else rows.push({...old, discs: []})
    }
  }
  const lines: (Part & {x: number; y: number; label: string; icon?: CardIconName; whole: string})[] = []
  let y: number = m.top
  for (const row of rows) {
    const prior = compare ? before.find(old => old.label === row.label) : undefined
    const content = rowContent(row, prior, compare, locale)
    let x = 0
    let leading = true
    for (const given of content.parts) {
      const part = pilledPart(given, room, scale)
      const style = part.note || part.discs ? 'prose' : 'mono'
      const advance = cardTextWidth('x', style, scale)
      // A request method's pill leads its text, and takes its room (`SvgHttpMethod`).
      const pill = part.method === undefined ? 0 : svgMethodWidth(part.method, scale) + svgMethodMetrics.gap
      const text = cutText(part.text, Math.max(1, Math.floor((room - pill - (part.discs ? m.disc + m.labelGap : 0)) / advance)))
      const label = pill + cardTextWidth(text, style, scale)
      const limit = Math.max(1, 1 + Math.floor((room - label - m.labelGap - m.disc) / m.stride))
      const discs = part.discs ?? []
      for (let start = 0; start < Math.max(1, discs.length); start += limit) {
        const slice = discs.slice(start, start + limit)
        const last = start + limit >= discs.length
        const size = (slice.length ? m.disc + (slice.length - 1) * m.stride + m.labelGap : 0) + (last ? label : 0)
        if (x && x + size > room) {
          x = 0
          y += m.row + m.gap
        }
        lines.push({
          ...part,
          whole: part.text,
          text: last ? text : '',
          x,
          y,
          label: row.label,
          ...(leading ? {icon: content.icon} : {}),
          ...(slice.length ? {discs: slice} : {}),
        })
        x += Math.ceil(size) + (part.discs ? m.groupGap : m.labelGap)
        leading = false
      }
    }
    if (!leading) y += m.row + m.gap
  }
  return {lines, height: lines.length ? y - m.gap + m.bottom : 0}
}

/** Reserve both sides' maximum height for playback, or the union's in diff mode. */
export function cardSection(
  row: {before?: Entity | undefined; after?: Entity | undefined},
  band: CardBand,
  width: number,
  scale: number,
  diff: boolean,
  locale?: string,
) {
  const was = row.before ? band(row.before) : []
  const now = row.after ? band(row.after) : []
  const before = layoutBand([], was, width, scale, false, locale)
  const after = layoutBand(diff ? was : [], now, width, scale, diff && Boolean(row.before && row.after), locale)
  const height = diff ? after.height : Math.max(before.height, after.height)
  return {before, after, height}
}
