// A summary figure's noun in the viewer's language: a renderer names the definition's noun a count is in
// (`SummaryCountNoun.definition`), and the host words it from the definition's catalogs (decision 0099).
import {definitionNoun} from '@githubnext/projections-renderer-sdk/presentation'
import type {FrameCatalog, SummaryItem} from '@githubnext/projections-renderer-sdk/protocol'

/**
 * `items` with each count's noun that names the definition's (`noun.definition`) as the first locale of `locale`'s
 * chain words it in the definition's `catalogs`, its forms, grammar and locale included (`definitionNoun`); a noun no
 * catalog of the chain words keeps the renderer's English, and without catalogs `items` are as they came.
 */
export function definitionNouns(
  items: SummaryItem[] | undefined,
  catalogs: Readonly<Record<string, FrameCatalog>> | undefined,
  locale: string,
): SummaryItem[] | undefined {
  if (!items || !catalogs) return items
  const environment = {locale, messages: {definition: catalogs}}
  return items.map(item => {
    const pointer = item.type === 'fact' ? undefined : item.noun?.definition
    const noun = pointer === undefined ? undefined : definitionNoun(environment, pointer)
    if (item.type === 'fact' || !noun) return item
    else return {...item, noun}
  })
}
