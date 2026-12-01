// The kit's categories as a hook, with a swatch for each category's color.
import {useMemo, type ReactElement} from 'react'
import {categoriesOf, type CategorizedRow, type Categories, type CategoriesOptions} from '../categories.js'
import type {Category} from '../palette.js'

/** What `useCategories` returns: `categoriesOf`'s palette, colors and legend, and a swatch per category. */
export interface CategoriesView extends Categories {
  /** A category's color as a dot (`Swatch`). */
  swatch: (key: string) => ReactElement
}

/**
 * `categoriesOf` (the categories of comparison rows, ranked over both revisions), computed once per document and
 * option set, with a swatch per category. Report the legend with `useLegend(props.reportLegend, categories.legend)`.
 */
export function useCategories<T>(
  rows: readonly CategorizedRow<T>[],
  key: (item: T) => string | Category | undefined,
  {colorMode, title, limit, weight, distinct, pinned}: CategoriesOptions<T>,
): CategoriesView {
  return useMemo(() => {
    const categories = categoriesOf(rows, key, {
      title,
      ...(colorMode === undefined ? {} : {colorMode}),
      ...(limit === undefined ? {} : {limit}),
      ...(weight === undefined ? {} : {weight}),
      ...(distinct === undefined ? {} : {distinct}),
      ...(pinned === undefined ? {} : {pinned}),
    })
    return {...categories, swatch: (category: string) => <Swatch category={category} color={categories.color(category)} />}
  }, [rows, key, colorMode, title, limit, weight, distinct, pinned])
}

/**
 * A category's color as a small dot, marked `data-projections-category` so the renderer checks read it as a
 * categorical color. `color` is the category's paint (`Categories.color(key)`).
 */
export function Swatch({category, color, size = 'sm'}: {category: string; color: string; size?: 'sm' | 'md'}) {
  return <span className="pk-swatch" data-projections-category={category} data-size={size} style={{background: color}} aria-hidden="true" />
}
