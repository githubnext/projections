// Card facts a definition can ask for: a data field's values as badges or worded labels, a text field as a subtitle,
// the icon a field names, a numeric field to size cards by, a card color by kind or data field, which relationship
// kinds to draw and a color per relationship kind, each described in the host legend.
import {presentationFields, type Entity, type Relationship} from '@githubnext/projections-schemas'
import type {CardAccent, CardBadge, CardMetrics, ComparisonModel, LegendItem, RendererLegend} from '@githubnext/projections-renderer-kit'
import {badgeValues, colorValue, iconValue, pointerField, textValue} from './facts/fields.js'
import {headerNumbers, type MetricField} from './facts/metrics.js'
import {factPalette} from './facts/palette.js'

export * from './facts/fields.js'
export * from './facts/controls.js'
export * from './facts/changes.js'
export * from './facts/icons.js'
export * from './facts/metrics.js'
export * from './facts/palette.js'

export interface CardFacts {
  metrics?: CardMetrics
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
  metrics?: readonly MetricField[]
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
  const {header, sizeField} = headerNumbers(model, options.metrics, options.sizeBy, options.locale)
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
  const legendTitle = () => {
    if (colorBy) return field ?? 'Kind'
    return options.kinds.length ? 'Relationships' : 'Cards'
  }
  const title = legendTitle()
  // What the number on each card is has no swatch: it is said in words.
  const sizeItems: LegendItem[] = sizeField === undefined ? [] : [{label: `Number on each card: ${sizeField}`}]
  const items = [...cardItems, ...edgeItems, ...sizeItems]
  // A presentation field's values (`presentationFields`) are never a change: a matched pair's Before card shows After's.
  const presentation = presentationFields(model)
  const presented = new Map<Entity, {after: Entity; fields: ReadonlySet<string>}>()
  for (const row of model.entities) {
    if (row.before && row.after) presented.set(row.before, {after: row.after, fields: presentation.of('entities', row.before, row.after)})
  }
  const values = (entity: Entity, key: string) => {
    const pair = presented.get(entity)
    return badgeValues(pair?.fields.has(key) ? pair.after : entity, key)
  }
  // Highlights first, then labels and badges on pills, then the quiet tags.
  const badgeParts: ((entity: Entity) => CardBadge[])[] = []
  if (highlightField !== undefined) {
    badgeParts.push(entity => values(entity, highlightField).map(text => ({text, tone: 'highlight' as const})))
  }
  if (labelField !== undefined) badgeParts.push(entity => values(entity, labelField).map(text => ({text, prose: true})))
  if (badgeField !== undefined) badgeParts.push(entity => values(entity, badgeField))
  if (tagField !== undefined) badgeParts.push(entity => values(entity, tagField).map(text => ({text, tone: 'quiet' as const})))
  return {
    ...header,
    ...(badgeParts.length ? {badges: (entity: Entity) => badgeParts.flatMap(part => part(entity))} : {}),
    ...(subtitleField === undefined ? {} : {subtitle: (entity: Entity) => textValue(entity, subtitleField)}),
    ...(iconField === undefined ? {} : {icon: (entity: Entity) => iconValue(entity, iconField)}),
    ...(colorBy && palette
      ? {
          accent: (entity: Entity) => {
            const value = colorValue(entity, colorBy)
            if (value === undefined) return undefined
            // The kind is already in the card's name; a boolean's value names its field.
            const accentLabel = () => {
              if (!field) return ''
              return typeof entity.data?.[field] === 'boolean' ? value : `${field}: ${value}`
            }
            const label = accentLabel()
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
