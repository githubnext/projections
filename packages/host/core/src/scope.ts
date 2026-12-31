// What the Changes scope leaves out, in words every host's UI shows.
import type {ScopeHidden} from './projection/filtering.js'
import type {MessageWord} from '@githubnext/projections-renderer-sdk/presentation'
import {formatHostMessage, hostMessageWord, hostMessages, type HostMessages} from './messages.js'
import {countNoun} from './summary-words.js'

/**
 * What the Changes scope leaves out, as one phrase in the host's `messages` (its English by default):
 * `Hiding 45 unchanged tables, 380 columns and 12 indexes` (`scope.hiding`), each kind counted in its noun's form
 * (`scope.hidden-count`), or for a kind nothing names, as written (`scope.hidden-kind`): `Hiding unchanged table (57)
 * and 2 indexes`. Undefined when it hides nothing.
 */
export function scopeHiddenText(hidden: readonly ScopeHidden[], messages: HostMessages = hostMessages): string | undefined {
  if (!hidden.length) return undefined
  const things = hidden.map((item, index) => hiddenKind(item, index === 0 ? 'first' : 'next', messages))
  return formatHostMessage('scope.hiding', {things}, messages)
}

/** One kind the Changes scope hides, counted, as `scope.hiding` lists it at `position` (`first`, else `next`). */
function hiddenKind(item: ScopeHidden, position: 'first' | 'next', messages: HostMessages): MessageWord {
  const {noun, kind, count} = item
  // The host's own words, so the list says them as words rather than isolating them as data.
  if (noun) {
    const said = countNoun(item, noun, 'scope.hidden-count', messages)
    const text = formatHostMessage('scope.hidden-count', {count, noun: said, position}, messages)
    return hostMessageWord(text, 'scope.hidden-count', messages)
  } else return hostMessageWord(formatHostMessage('scope.hidden-kind', {count, kind, position}, messages), 'scope.hidden-kind', messages)
}

/** A noun that says "hidden" itself ("hidden built-in tools", "tools hidden"), which the short words can't follow with it again. */
const saysHidden = /\bhidden\b/iu

/**
 * The summary bar's short words for what the Changes scope leaves out, live and in a static image alike, in the host's
 * `messages` (its English by default): `57 unchanged tables hidden` when it is of one kind (`scope.hidden-short`;
 * `service (57) unchanged, hidden` for a kind nothing names, `scope.hidden-short-kind`), else the generic
 * `60 unchanged items hidden` (`scope.hidden-short-items`), as for a kind whose noun says "hidden" itself. The live
 * bar's tooltip (`scopeHiddenText`) names each kind; an image, which has none, counts each kind in its other figures.
 * Undefined when it hides nothing.
 */
export function scopeHiddenShort(hidden: readonly ScopeHidden[], messages: HostMessages = hostMessages): string | undefined {
  const [first] = hidden
  if (!first) return undefined
  const count = hidden.reduce((total, item) => total + item.count, 0)
  const noun = hidden.length === 1 ? first.noun : undefined
  // Whether its noun says "hidden" itself is read from its English words.
  const english = first.sourceNoun ?? noun
  const named =
    noun && english && !saysHidden.test(`${english.singular} ${english.plural}`)
      ? countNoun(first, noun, 'scope.hidden-short', messages)
      : undefined
  if (hidden.length === 1 && !noun) return formatHostMessage('scope.hidden-short-kind', {count, kind: first.kind}, messages)
  else if (named) return formatHostMessage('scope.hidden-short', {count, noun: named}, messages)
  else return formatHostMessage('scope.hidden-short-items', {count}, messages)
}

/**
 * Why the scope switch has nothing to switch: every item is a change or gives one context.
 *
 * @deprecated Say `scopeChoice`'s `noteTitle`, the `scope.nothing-hidden-title` message with the number of changes, in
 *   the host's words (deprecations: host-nothing-hidden-title).
 */
export const nothingHiddenTitle = 'Nothing hidden: every item is a change or gives one context'

/** The scope switch's tooltip when it has nothing to switch, with how many changes it shows (`changes`). */
export const nothingHiddenNote = (changes: number, messages: HostMessages = hostMessages): string =>
  formatHostMessage('scope.nothing-hidden-title', {count: changes}, messages)
