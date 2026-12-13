// What the Changes scope leaves out, in words every host's UI shows.
import {kindCountText} from '@githubnext/projections-renderer-sdk/presentation'
import type {ScopeHidden} from './projection/filtering.js'

/**
 * What the Changes scope leaves out, as one phrase: `Hiding 45 unchanged tables, 380 columns and 12 indexes`. Undefined
 * when it hides nothing.
 */
export function scopeHiddenText(hidden: readonly ScopeHidden[]): string | undefined {
  const [first] = hidden
  if (!first) return undefined
  const parts = hidden.map(item => kindCountText(item.count, item.kind, item.noun, 'en-US'))
  const list = parts.length > 1 ? `${parts.slice(0, -1).join(', ')} and ${parts.at(-1)!}` : parts[0]!
  // A kind nothing names leads as written, so "unchanged" can't follow its count.
  return first.noun ? `Hiding ${list.replace(/^(\S+) /u, '$1 unchanged ')}` : `Hiding unchanged ${list}`
}

/**
 * The summary bar's short words for what the Changes scope leaves out: `57 unchanged tables hidden` when it is of one
 * kind (`service (57) unchanged, hidden` for a kind nothing names), else the generic `60 unchanged items hidden` (its
 * tooltip, `scopeHiddenText`, names each kind). Undefined when it hides nothing.
 */
export function scopeHiddenShort(hidden: readonly ScopeHidden[]): string | undefined {
  const [first] = hidden
  if (!first) return undefined
  const count = hidden.reduce((total, item) => total + item.count, 0)
  if (hidden.length === 1 && !first.noun) return `${kindCountText(count, first.kind, undefined, 'en-US')} unchanged, hidden`
  const noun = hidden.length === 1 && first.noun ? first.noun : {singular: 'item', plural: 'items'}
  return `${count.toLocaleString('en-US')} unchanged ${count === 1 ? noun.singular : noun.plural} hidden`
}

/** Why the scope switch has nothing to switch: every item is a change or gives one context. */
export const nothingHiddenTitle = 'Nothing hidden: every item is a change or gives one context'
