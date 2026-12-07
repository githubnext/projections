// What the Changes scope leaves out, in words every host's UI shows.
import type {ScopeHidden} from './projection/filtering.js'

/**
 * What the Changes scope leaves out, as one phrase: `Hiding 45 unchanged tables, 380 columns and 12 indexes`. Undefined
 * when it hides nothing.
 */
export function scopeHiddenText(hidden: readonly ScopeHidden[]): string | undefined {
  if (!hidden.length) return undefined
  const parts = hidden.map(item => `${item.count.toLocaleString('en-US')} ${item.count === 1 ? item.noun.singular : item.noun.plural}`)
  const list = parts.length > 1 ? `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)!}` : parts[0]!
  return `Hiding ${list.replace(/^(\S+) /u, '$1 unchanged ')}`
}

/**
 * The summary bar's short words for what the Changes scope leaves out: `57 unchanged tables hidden` when it is of one
 * kind, else the generic `60 unchanged items hidden` (its tooltip, `scopeHiddenText`, names each kind). Undefined when it
 * hides nothing.
 */
export function scopeHiddenShort(hidden: readonly ScopeHidden[]): string | undefined {
  const [first] = hidden
  if (!first) return undefined
  const count = hidden.reduce((total, item) => total + item.count, 0)
  const noun = hidden.length === 1 ? first.noun : {singular: 'item', plural: 'items'}
  return `${count.toLocaleString('en-US')} unchanged ${count === 1 ? noun.singular : noun.plural} hidden`
}

/** Why the scope switch has nothing to switch: every item is a change or gives one context. */
export const nothingHiddenTitle = 'Nothing hidden: every item is a change or gives one context'
