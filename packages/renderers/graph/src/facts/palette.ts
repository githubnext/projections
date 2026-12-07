// The colors of a document's card values and relationship kinds, from one palette, and never a change hue for a
// relationship kind.
import type {ThemeTokenName} from '@githubnext/projections-renderer-sdk/protocol'
import {
  categoryPalette,
  languageCategory,
  plainCategory,
  type ComparisonModel,
  type Palette,
  type PaletteEntry,
} from '@githubnext/projections-renderer-kit'
import {colorValue} from './fields.js'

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
