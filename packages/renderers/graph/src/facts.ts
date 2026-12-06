// Card facts a definition can ask for: a data field's values as badges or worded labels, a text field as a subtitle,
// the icon a field names, a numeric field to size cards by, a card color by kind or data field, which relationship
// kinds to draw and a color per relationship kind, each described in the host legend.
import type {Entity, Relationship} from '@githubnext/projections-schemas'
import type {ThemeTokenName} from '@githubnext/projections-renderer-sdk/protocol'
import {
  categoryPalette,
  languageCategory,
  plainCategory,
  type CardAccent,
  type CardBadge,
  type ComparisonModel,
  type LegendItem,
  type Palette,
  type PaletteEntry,
  type RendererLegend,
} from '@githubnext/projections-renderer-kit'
import {badgeValues, colorValue, iconValue, numberValue, pointerField, textValue} from './facts/fields.js'
import {compactNumbers} from './facts/numbers.js'

export * from './facts/fields.js'
export * from './facts/controls.js'
export * from './facts/changes.js'
export * from './facts/icons.js'

/** The colors of a document's card values and relationship kinds, from one palette so no two share a color. */
export function factPalette(
  model: ComparisonModel,
  colorBy: string | undefined,
  kinds: readonly string[],
  colorMode: 'light' | 'dark',
): Palette | undefined {
  const categories: {category: ReturnType<typeof plainCategory>; weight: number}[] = []
  if (colorBy) {
    const values = model.entities.map(row => colorValue((row.after ?? row.before)!, colorBy)).filter(value => value !== undefined)
    // A field naming programming languages (`Rust`, `TypeScript`) takes their GitHub colors, as everywhere else.
    const languages = colorBy !== 'kind' && values.length > 0 && values.every(value => languageCategory(value).language)
    for (const value of values) {
      categories.push({
        category: languages ? {...languageCategory(value), key: `card:${value}`, label: value} : plainCategory(`card:${value}`, value),
        weight: 1,
      })
    }
  }
  for (const kind of kinds) {
    const count = model.relationships.filter(row => (row.after ?? row.before)!.kind === kind).length
    // After every card value, so relationship kinds never take a card value's slot.
    categories.push({category: plainCategory(`edge:${kind}`, kind), weight: -1 / (1 + count)})
  }
  return categories.length ? calmRelationships(categoryPalette(categories, colorMode)) : undefined
}

/** The palette slots clear of the change hues, in palette order: a line in any other would read as added or removed. */
const calmTokens = [
  'chart-1',
  'chart-2',
  'chart-3',
  'chart-4',
  'chart-5',
  'chart-6',
  'chart-7',
  'chart-8',
] as const satisfies readonly ThemeTokenName[]

/**
 * `palette` with each relationship kind that took a change-hued slot (its key's hash chose it) moved to a free calm
 * one, so no relationship reads as a change, in a pane or anywhere. Card values keep their colors.
 */
function calmRelationships(palette: Palette): Palette {
  const taken = new Set(palette.ranked.map(entry => entry.slot))
  const moved = new Map<string, PaletteEntry>()
  for (const entry of palette.ranked) {
    if (!entry.category.key.startsWith('edge:') || entry.pinned || entry.slot <= calmTokens.length) continue
    const free = [...calmTokens.entries()].find(([index]) => !taken.has(index + 1))
    if (!free) continue
    const [index, token] = free
    taken.add(index + 1)
    moved.set(entry.category.key, {...entry, slot: index + 1, paint: `var(--projections-${token})`, swatch: {token}})
  }
  if (!moved.size) return palette
  const entry = (key: string) => moved.get(key) ?? palette.entry(key)
  return {
    ranked: palette.ranked.map(item => moved.get(item.category.key) ?? item),
    entry,
    paintOf: key => entry(key)?.paint ?? palette.paintOf(key),
  }
}

export interface CardFacts {
  badges?: (entity: Entity) => readonly CardBadge[] | undefined
  subtitle?: (entity: Entity) => string | undefined
  /** The card icon a field names (`cardIconNames`), before the card's kind line. */
  icon?: (entity: Entity) => string | undefined
  /** The size field's number, compact (`12K`), at the right of a card's kind line. */
  detail?: (entity: Entity) => string | undefined
  accent?: (entity: Entity) => CardAccent | undefined
  relationshipColor?: (relationship: Relationship) => string | undefined
  legend: RendererLegend | undefined
}

/**
 * How each card writes its size field's number: compactly (`12K`), and for an item whose number changed, as precisely
 * as it takes to tell its two values apart (`1.8T → 1.83T`), both revisions alike.
 */
function sizeFormats(model: ComparisonModel, field: string, locale: string | undefined) {
  const plain = compactNumbers([], locale)
  const changed = new Map<string, (value: number) => string>()
  for (const {before, after} of model.entities) {
    const values = [before && numberValue(before, field), after && numberValue(after, field)]
    if (!before || !after || values[0] === undefined || values[1] === undefined || values[0] === values[1]) continue
    const format = compactNumbers([values[0], values[1]], locale)
    changed.set(before.id, format).set(after.id, format)
  }
  return (entity: Entity) => changed.get(entity.id) ?? plain
}

/** The card fact control values (pointers or `none`) a document's cards are drawn with. */
export interface CardFactOptions {
  badges: string
  colorBy: string
  kinds: readonly string[]
  colorMode: 'light' | 'dark'
  labels?: string
  highlights?: string
  tags?: string
  subtitle?: string
  icon?: string
  sizeBy?: string
  locale?: string | undefined
}

/** The canvas props and the legend for the chosen facts. */
export function cardFacts(model: ComparisonModel, options: CardFactOptions): CardFacts {
  const badgeField = pointerField(options.badges)
  const labelField = pointerField(options.labels ?? 'none')
  const highlightField = pointerField(options.highlights ?? 'none')
  const tagField = pointerField(options.tags ?? 'none')
  const subtitleField = pointerField(options.subtitle ?? 'none')
  const iconField = pointerField(options.icon ?? 'none')
  const sizeField = pointerField(options.sizeBy ?? 'none')
  const compact = sizeField === undefined ? undefined : sizeFormats(model, sizeField, options.locale)
  const colorBy = options.colorBy === 'kind' || pointerField(options.colorBy) !== undefined ? options.colorBy : undefined
  const palette = factPalette(model, colorBy, options.kinds, options.colorMode)
  const field = colorBy && colorBy !== 'kind' ? pointerField(colorBy) : undefined
  const swatch = (key: string) => palette?.entry(key)?.swatch ?? {}
  const cardItems: LegendItem[] = []
  const edgeItems: LegendItem[] = options.kinds.map(kind => ({label: kind, ...swatch(`edge:${kind}`), shape: 'line'}))
  for (const entry of palette?.ranked ?? []) {
    if (entry.category.key.startsWith('card:')) cardItems.push({label: entry.category.label, ...entry.swatch})
  }
  // The title names what colors the cards (a field's name verbatim); relationship kinds are lines, which say what they are.
  const title = colorBy ? (field ?? 'Kind') : options.kinds.length ? 'Relationships' : 'Cards'
  // What the number on each card is has no swatch: it is said in words.
  const sizeItems: LegendItem[] = sizeField === undefined ? [] : [{label: `Number on each card: ${sizeField}`}]
  const items = [...cardItems, ...edgeItems, ...sizeItems]
  // Highlights first, then labels and badges on pills, then the quiet tags.
  const badgeParts: ((entity: Entity) => CardBadge[])[] = []
  if (highlightField !== undefined) {
    badgeParts.push(entity => badgeValues(entity, highlightField).map(text => ({text, tone: 'highlight' as const})))
  }
  if (labelField !== undefined) badgeParts.push(entity => badgeValues(entity, labelField).map(text => ({text, prose: true})))
  if (badgeField !== undefined) badgeParts.push(entity => badgeValues(entity, badgeField))
  if (tagField !== undefined) badgeParts.push(entity => badgeValues(entity, tagField).map(text => ({text, tone: 'quiet' as const})))
  return {
    ...(badgeParts.length ? {badges: (entity: Entity) => badgeParts.flatMap(part => part(entity))} : {}),
    ...(subtitleField === undefined ? {} : {subtitle: (entity: Entity) => textValue(entity, subtitleField)}),
    ...(iconField === undefined ? {} : {icon: (entity: Entity) => iconValue(entity, iconField)}),
    ...(compact === undefined || sizeField === undefined
      ? {}
      : {
          detail: (entity: Entity) => {
            const value = numberValue(entity, sizeField)
            return value === undefined ? undefined : compact(entity)(value)
          },
        }),
    ...(colorBy && palette
      ? {
          accent: (entity: Entity) => {
            const value = colorValue(entity, colorBy)
            if (value === undefined) return undefined
            // The kind is already in the card's name; a boolean's value names its field.
            const label = !field ? '' : typeof entity.data?.[field] === 'boolean' ? value : `${field}: ${value}`
            return {paint: palette.paintOf(`card:${value}`), label, category: value}
          },
        }
      : {}),
    ...(options.kinds.length && palette
      ? {relationshipColor: (relationship: Relationship) => palette.paintOf(`edge:${relationship.kind}`)}
      : {}),
    legend: items.length ? {title, items} : undefined,
  }
}
