// Categorical colors for a renderer's items, ranked over both revisions, with the host legend.
import type {ColorMode, RendererLegend, ThemeTokenName} from '@githubnext/projections-renderer-sdk/protocol'
import {categoryPalette, paletteLegend, plainCategory, type Category, type Palette} from './palette.js'

/** A comparison row as `categoriesOf` reads it: either revision's item. */
export interface CategorizedRow<T> {
  /** The item in Before, if it has one. */
  before?: T | undefined
  /** The item in After, if it has one. */
  after?: T | undefined
}

/** How `categoriesOf` colors and keys its categories. */
export interface CategoriesOptions<T> {
  /** The host theme's color mode (`RendererProps.colorMode`), for language colors. */
  colorMode?: ColorMode
  /** The legend's title, such as `Languages` or `Tools`. */
  title: string
  /** How many categories the legend names before "N other types"; 14 by default. */
  limit?: number
  /** An item's weight, for ranking; 1 by default, so categories rank by how many items they have in both revisions. */
  weight?: (item: T) => number
  /** Choose each color to stand as far as possible from those already used (`PaletteOptions.distinct`). */
  distinct?: boolean
  /** Categories whose color is set, such as a definition's kind colors (`PaletteOptions.pinned`). */
  pinned?: ReadonlyMap<string, ThemeTokenName>
}

/** What `categoriesOf` returns. */
export interface Categories {
  /** The palette, for anything beyond the color and the legend (`Palette.entry`, `Palette.ranked`). */
  palette: Palette
  /** A category key's color, as CSS paint; the neutral "other" color for a key the items don't have. */
  color: (key: string) => string
  /** The host's legend: the categories ranked over both revisions. Report it with `useLegend`. */
  legend: RendererLegend
}

/**
 * The categories of a set of comparison rows, colored from the kit's categorical palette (`categoryPalette`) and
 * ranked over both revisions, so a category keeps its color, and its place in the legend, from Before to After and
 * at every progress. `key` gives an item's category: a key, a `Category` (`languageCategory(name)` for a language's
 * color) or `undefined` for none. Pass stable functions (defined outside the component, or memoized), so the palette
 * is computed once per document.
 */
export function categoriesOf<T>(
  rows: Iterable<CategorizedRow<T>>,
  key: (item: T) => string | Category | undefined,
  options: CategoriesOptions<T>,
): Categories {
  const weighed: {category: Category; weight: number}[] = []
  for (const row of rows) {
    for (const item of [row.before, row.after]) {
      if (item === undefined) continue
      const found = key(item)
      if (found === undefined) continue
      weighed.push({category: typeof found === 'string' ? plainCategory(found) : found, weight: options.weight?.(item) ?? 1})
    }
  }
  const palette = categoryPalette(weighed, options.colorMode, {
    ...(options.distinct === undefined ? {} : {distinct: options.distinct}),
    ...(options.pinned === undefined ? {} : {pinned: options.pinned}),
  })
  return {palette, color: palette.paintOf, legend: paletteLegend(palette, options.title, options.limit)}
}
