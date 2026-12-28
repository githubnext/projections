// Messages with arguments: Unicode MessageFormat 2 (decision 0099), formatted by the `messageformat` library until
// browsers ship `Intl.MessageFormat`, with the functions of the `kit` namespace (`messageFunctions`). The kit and the
// host format every message here, so both choose a noun's form, and join a list, the same way.
import {MessageFormat, parseMessage, validate, type MessagePart} from 'messageformat'
import {messageFunctions} from './messages/functions.js'
import {textOf} from './messages/values.js'

export {messageFunctions, messageWord, MessageWord, type MessageNoun, type NounData} from './messages/functions.js'
export {
  isLocaleTag,
  localeChain,
  messageResolver,
  type MessageCatalog,
  type MessageCatalogs,
  type ResolvedMessage,
} from './messages/catalogs.js'

/** One piece of a formatted message (`formatMessageParts`): its own text, or an argument's value as it was given. */
export type MessagePiece = {type: 'text'; value: string} | {type: 'value'; value: unknown}

/**
 * How a message is formatted: `isolate: false` for words that are spoken, never drawn (an accessible name, text for
 * assistive technology), which have no bidirectional reordering to guard against.
 */
export interface MessageFormatting {
  /** Whether each data argument is wrapped in first-strong isolates (U+2068, U+2069); true by default. */
  isolate?: boolean
}

/** Each message's formatter, by locale, isolation and source: a catalog's messages are few, and each is formatted often. */
const formatters = new Map<string, MessageFormat<string>>()

/** Messages that already warned of an error, so each warns once. */
const warned = new Set<string>()

/** `source` ready to format in `locale`, made once. */
function formatter(source: string, locale: string, {isolate = true}: MessageFormatting): MessageFormat<string> {
  const key = `${locale}\u0000${String(isolate)}\u0000${source}`
  const made = formatters.get(key)
  if (made) return made
  const bidiIsolation = isolate ? 'default' : 'none'
  const created = new MessageFormat<string>(locale, source, {functions: {...messageFunctions}, bidiIsolation})
  formatters.set(key, created)
  return created
}

/** Warns once of an error formatting `source`; the message still says what it can, `{$name}` for an argument it lacks. */
function warnOnce(source: string): (error: unknown) => void {
  return error => {
    if (warned.has(source)) return
    warned.add(source)
    const reason = error instanceof Error ? error.message : textOf(error)
    // eslint-disable-next-line no-console -- a message's author's mistake the page would otherwise only show as `{$name}`
    console.warn(`Message "${source}": ${reason}`)
  }
}

/**
 * `source`, a MessageFormat 2 message, formatted in `locale` with `args`, and the `kit` functions (`messageFunctions`).
 * Each argument but a word of a known language (`:kit:noun`, `:kit:list`, a number, a `MessageWord`) is wrapped in Unicode's
 * first-strong isolates (U+2068 and U+2069), so a right-to-left label can't reorder the sentence around it, unless
 * `formatting.isolate` is false, for words that are only spoken.
 */
export function formatMessage(
  source: string,
  locale: string,
  args: Readonly<Record<string, unknown>> = {},
  formatting: MessageFormatting = {},
): string {
  return formatter(source, locale, formatting).format({...args}, warnOnce(source))
}

/** The text of a formatted part's own parts: a number's digits and separators. */
function innerText(parts: readonly {value?: unknown}[]): string {
  return parts.map(inner => textOf(inner.value)).join('')
}

/** A formatted part's pieces: a list's items and literals, an argument given as anything but text as itself, else text. */
function partPieces(part: MessagePart<string>): MessagePiece[] {
  const parts = 'parts' in part && Array.isArray(part.parts) ? part.parts : undefined
  if (part.type === 'kit:list' && parts) {
    return parts.map(piece =>
      piece.type === 'element' && typeof piece.value === 'object' && piece.value !== null
        ? {type: 'value', value: piece.value}
        : {type: 'text', value: textOf(piece.value)},
    )
  }
  if (part.type === 'unknown' && 'value' in part) return [{type: 'value', value: part.value}]
  // An argument it couldn't resolve, said as its placeholder (`{$name}`), as `formatMessage` says it.
  if (part.type === 'fallback' && 'source' in part) return [{type: 'text', value: `{${part.source}}`}]
  if ('value' in part && part.value !== undefined) return [{type: 'text', value: textOf(part.value)}]
  else return [{type: 'text', value: parts ? innerText(parts) : ''}]
}

/** Whether the part at `index` isolates an element (its neighbour is one), which needs none: it is an element of its own. */
function isolatesElement(parts: readonly MessagePart<string>[], index: number): boolean {
  if (parts[index]?.type !== 'bidiIsolation') return false
  return parts[index + 1]?.type === 'unknown' || parts[index - 1]?.type === 'unknown'
}

/**
 * `formatMessage`'s pieces: the message's text, and each argument given as anything but text (an element) as itself,
 * in order, so a component can draw elements inside a message. An element isn't isolated: it is an element of its own.
 */
export function formatMessageParts(
  source: string,
  locale: string,
  args: Readonly<Record<string, unknown>> = {},
  formatting: MessageFormatting = {},
): MessagePiece[] {
  const parts = formatter(source, locale, formatting).formatToParts({...args}, warnOnce(source))
  const pieces: MessagePiece[] = []
  for (const [index, part] of parts.entries()) {
    if (isolatesElement(parts, index)) continue
    for (const piece of partPieces(part)) {
      const last = pieces.at(-1)
      if (piece.type === 'text' && last?.type === 'text') pieces[pieces.length - 1] = {type: 'text', value: last.value + piece.value}
      else pieces.push(piece)
    }
  }
  return pieces
}

/**
 * The arguments `source` takes, by name (`count` and `noun` for `{$count} unchanged {$noun :kit:noun}`), not the names
 * it declares itself (`.local`). Throws a `MessageSyntaxError` when `source` isn't a MessageFormat 2 message.
 */
export function messageArguments(source: string): ReadonlySet<string> {
  return validate(parseMessage(source)).variables
}
