// The `kit` namespace's MessageFormat 2 functions (decision 0099): a noun's form for a count, its gender and other
// traits a language selects on, a list joined as a language joins one, and the case a word starts with.
import {DefaultFunctions, getLocaleDir, type MessageFunction, type MessageValue} from 'messageformat/functions'
import {nounLocale, pairLength, serialListLength} from '../../constants.js'
import type {NounForms, NounVariant} from '../../protocol/frame-messages.js'
import {formOf} from './noun-forms.js'
import {numberOf, plainOf, textOf} from './values.js'

/** A noun's words and grammar, as a message reads them (see `MessageNoun`). */
export interface NounData {
  /** Its form for one item, CLDR's `one`. */
  singular: string
  /** Its form for any other count, CLDR's `other`. */
  plural: string
  /**
   * Its forms by CLDR plural category in its language (`one`, `few`, `many`, `other`), where it has more than English's
   * two: `:kit:noun` says `forms[category] ?? forms.other`, and `singular` and `plural` aren't read.
   */
  forms?: NounForms | undefined
  /** Its forms in each case its language's messages use (`:kit:noun case=accusative`); a case it doesn't list says `forms`. */
  cases?: Readonly<Record<string, NounForms>> | undefined
  /** Other named sets of its forms (`:kit:noun variant=definite`); a variant it doesn't list says its own forms. */
  variants?: Readonly<Record<string, NounVariant>> | undefined
  /** Its grammatical gender, as the language's messages name it (`masculine`, `feminine`). */
  gender?: string | undefined
  /** Any other property its language's grammar selects on, by name: `{animacy: 'animate'}`. */
  traits?: Readonly<Record<string, string>> | undefined
  /**
   * The BCP 47 locale its words are in, whose plural rules choose its form for a count: a noun keeps the language its
   * entry came from, so a Japanese message with only an English noun says `1 workflow`. English by default.
   */
  locale?: string | undefined
}

/**
 * A noun a message words (`:kit:noun`): its form for one item and for any other count, and, where the language has
 * them, its grammatical gender (`:kit:gender`) and other traits its grammar selects on, such as animacy (`:kit:trait`).
 * A string is a noun with one form for every count.
 */
export type MessageNoun = string | NounData

/** Whether `value` holds a noun's words. */
function isNounData(value: unknown): value is NounData {
  if (typeof value !== 'object' || value === null) return false
  return 'singular' in value && typeof value.singular === 'string' && 'plural' in value && typeof value.plural === 'string'
}

/** A noun's data, from a noun (`MessageNoun`) or a message's resolved value of one. */
function nounOf(input: unknown): NounData {
  const value = plainOf(input)
  if (isNounData(value)) return value
  const word = textOf(value)
  return {singular: word, plural: word}
}

/** A word's resolved value: said as `text`, in `locale`'s direction, so a word in the message's own language isn't isolated. */
function wordValue(type: string, text: string, locale: string): MessageValue<string> {
  const dir = getLocaleDir(locale)
  const known = dir === 'auto' ? {} : {dir}
  return {type, dir, toParts: () => [{type, locale, value: text, ...known}], toString: () => text, valueOf: () => text}
}

/**
 * `:kit:noun`: a noun's form for `count` (its plural category in the noun's own `locale`, by `Intl.PluralRules`), else its
 * form for one, as a noun stands before another word (`No workflow changes`). `case` (`accusative`) and `variant`
 * (`definite`) choose other forms a language builds its sentences with, where the noun has them (`cases`,
 * `variants`); a noun without them says its own forms, or its `singular` and `plural`, CLDR's `one` and `other`.
 */
const noun: MessageFunction<string> = (_context, options, input) => {
  const word = nounOf(input)
  const locale = word.locale ?? nounLocale
  const count = numberOf(options.count)
  const category = count === undefined ? 'one' : new Intl.PluralRules(locale).select(count)
  const kase = textOf(plainOf(options.case))
  const variant = textOf(plainOf(options.variant))
  return wordValue('kit:noun', formOf(word, category, kase, variant), locale)
}

/** A selector's value: never said, it selects the variant whose key is `key` (the catch-all `*` when none is). */
function selector(type: string, key: string | undefined): MessageValue<string> {
  return {type, selectKey: keys => (key !== undefined && keys.has(key) ? key : null), toString: () => key ?? ''}
}

/** `:kit:gender`: selects on a noun's grammatical gender (`.match $gender feminine {{…}}`); a noun without one takes `*`. */
const gender: MessageFunction<string> = (_context, _options, input) => selector('kit:gender', nounOf(input).gender)

/** `:kit:trait name=animacy`: selects on any other property a noun's grammar has, by its name; a noun without it takes `*`. */
const trait: MessageFunction<string> = (_context, options, input) => {
  const name = textOf(plainOf(options.name))
  return selector('kit:trait', name ? nounOf(input).traits?.[name] : undefined)
}

/** Whether `value` is a type of list `Intl.ListFormat` makes. */
function isListType(value: unknown): value is Intl.ListFormatType {
  return value === 'conjunction' || value === 'disjunction' || value === 'unit'
}

/** Whether `value` is a style of list `Intl.ListFormat` makes. */
function isListStyle(value: unknown): value is Intl.ListFormatStyle {
  return value === 'long' || value === 'short' || value === 'narrow'
}

/** Whether `text` starts with an acronym (`MCP tool`), whose capitals a change of case keeps. */
function startsAcronym(text: string): boolean {
  return /^\p{Lu}\p{Lu}/u.test(text)
}

/** `text` with its first letter lower-cased in `locale`, unless it starts an acronym. */
function lowerStart(text: string, locale: string): string {
  if (startsAcronym(text)) return text
  const [first = ''] = text
  return `${first.toLocaleLowerCase(locale)}${text.slice(first.length)}`
}

/** `text` with its first letter upper-cased in `locale`. */
function upperStart(text: string, locale: string): string {
  const [first = ''] = text
  return `${first.toLocaleUpperCase(locale)}${text.slice(first.length)}`
}

/** How `:kit:case` starts each word it is given: by its `style`, and by the word's place in a list. */
const caseStyles: Record<string, (text: string, index: number, locale: string) => string> = {
  lower: (text, _index, locale) => lowerStart(text, locale),
  upper: (text, _index, locale) => upperStart(text, locale),
  sentence: (text, index, locale) => (index === 0 ? text : lowerStart(text, locale)),
}

/**
 * `:kit:case style=…`: the case a word starts with, in the message's locale, for a word (a string or a noun's form) or
 * each word of a list. `lower` starts each lower-case, unless it starts an acronym (`MCP`); `upper` starts each with a
 * capital (a noun that starts a sentence); `sentence` keeps the first as it is and lower-cases the start of each after
 * it, a list read as one sentence (English's joined status: `Moved, replace and import`). A language that keeps each
 * word's case leaves it out.
 */
const kase: MessageFunction<string> = (context, options, input) => {
  const given = plainOf(input)
  const locale = context.locales[0] ?? nounLocale
  const style = caseStyles[textOf(plainOf(options.style))]
  const start = (item: unknown, index: number) => (style && typeof item === 'string' ? style(item, index, locale) : item)
  const value: unknown = Array.isArray(given) ? given.map(start) : start(given, 0)
  const text = Array.isArray(value) ? value.map(textOf).join(' ') : textOf(value)
  const dir = getLocaleDir(locale)
  const known = dir === 'auto' ? {} : {dir}
  return {
    type: 'kit:case',
    dir,
    toParts: () => [{type: 'kit:case', locale, value: text, ...known}],
    toString: () => text,
    valueOf: () => value,
  }
}

/** A list's pieces: each item as given (`element`), and the literal text between them. */
export interface ListPiece {
  type: 'element' | 'literal'
  value: unknown
}

/** What `Intl.ListFormat` reads for an item it can't read: Unicode's object replacement character. */
const opaqueItem = '\uFFFC'

/** An item's text, as `Intl.ListFormat` reads it to choose its words (Spanish's `e` before `Italia`). */
function itemText(item: unknown): string {
  const text = typeof item === 'string' ? item : ''
  return text === '' ? opaqueItem : text
}

/**
 * `items`' pieces as `format` lists them: each item in its place, whatever its value (an element too). The format reads
 * each text item's own text, since a language's joining word may depend on it.
 */
function formatted(format: Intl.ListFormat, items: readonly unknown[]): ListPiece[] {
  let next = 0
  return format.formatToParts(items.map(itemText)).map(part => {
    if (part.type === 'literal') return {type: 'literal', value: part.value}
    const item = items[next]
    next += 1
    return {type: 'element', value: item}
  })
}

/**
 * `items` as a list in `locale` (`Intl.ListFormat` with `options`): with `serial` false, the literal before the last of
 * three or more items is the one the language puts between the last two alone, so English says `a, b and c`, not
 * `a, b, and c`.
 */
function listPieces(items: readonly unknown[], locale: string, options: Intl.ListFormatOptions, serial: boolean): ListPiece[] {
  const format = new Intl.ListFormat(locale, options)
  const pieces = formatted(format, items)
  const last = pieces.findLastIndex(piece => piece.type === 'literal')
  if (serial || items.length < serialListLength || last < 0) return pieces
  const pair = formatted(format, items.slice(-pairLength)).find(piece => piece.type === 'literal')
  if (pair === undefined) return pieces
  else return pieces.with(last, pair)
}

/** Whether a list keeps English's serial comma: unless `serial` is `false`, as a literal or a boolean argument. */
function serialList(serial: unknown): boolean {
  return serial !== 'false' && serial !== false
}

/** `:kit:list`'s options for `Intl.ListFormat`, from the message's: its `type` and `style` where they are valid. */
function listOptions(options: Record<string, unknown>): Intl.ListFormatOptions {
  const type = plainOf(options.type)
  const style = plainOf(options.style)
  return {...(isListType(type) ? {type} : {}), ...(isListStyle(style) ? {style} : {})}
}

/**
 * `:kit:list`: a list argument's items joined as the message's locale joins them (`Intl.ListFormat`, with its `type`,
 * `conjunction` by default, and `style`, `long` by default). `serial=false` drops English's serial comma
 * (`a, b and c`). An item may be any value, which keeps its place in the message's parts; `:kit:case` sets the case its
 * words start with.
 */
const list: MessageFunction<string> = (context, options, input) => {
  const given = plainOf(input)
  // A word (`MessageWord`) is its text: a list says it as it says a string.
  const locale = context.locales[0] ?? nounLocale
  const items: readonly unknown[] = (Array.isArray(given) ? given : [given]).map(item => wordText(item, locale))
  const pieces = listPieces(items, locale, listOptions(options), serialList(plainOf(options.serial)))
  const text = pieces.map(piece => textOf(piece.value)).join('')
  const dir = getLocaleDir(locale)
  const known = dir === 'auto' ? {} : {dir}
  return {
    type: 'kit:list',
    dir,
    toParts: () => [{type: 'kit:list', locale, parts: pieces, ...known}],
    toString: () => text,
    valueOf: () => items,
  }
}

/**
 * Text in a language a message knows, such as another of the catalog's messages (a fold's label in `Show {$label}`):
 * an argument said in its language's direction, so it isn't isolated in a message of the same direction, where text of
 * unknown direction (a label, a path) is. Make one with `messageWord`.
 */
export class MessageWord extends String {
  /** The BCP 47 locale the text is in. */
  readonly locale: string

  constructor(text: string, locale: string) {
    super(text)
    this.locale = locale
  }
}

/**
 * A list item as a list in `locale` says it: a word (`MessageWord`) as its text, in first-strong isolates where its
 * language's direction isn't the list's, so it can't reorder the punctuation around it; anything else as given.
 */
function wordText(item: unknown, locale: string): unknown {
  if (!(item instanceof MessageWord)) return item
  else if (getLocaleDir(item.locale) === getLocaleDir(locale)) return item.toString()
  else return `\u2068${item.toString()}\u2069`
}

/** `text`, in `locale`, as an argument a message says in that language's direction (`MessageWord`). */
export function messageWord(text: string, locale: string): MessageWord {
  return new MessageWord(text, locale)
}

/** MF2's `:string`, which also formats an unannotated text argument, with a `MessageWord`'s direction its language's. */
const string: MessageFunction<string> = (context, options, input) => {
  const base = DefaultFunctions.string(context, options, input)
  if (input instanceof MessageWord && !context.dir) return {...base, dir: getLocaleDir(input.locale)}
  else return base
}

/**
 * The `kit` namespace's message functions, which every message the kit or a host formats may use: `:kit:noun`,
 * `:kit:gender`, `:kit:trait`, `:kit:list` and `:kit:case`, and MF2's `:string`, which knows a `MessageWord`'s direction.
 */
export const messageFunctions: Readonly<Record<string, MessageFunction<string>>> = {
  string,
  'kit:noun': noun,
  'kit:gender': gender,
  'kit:trait': trait,
  'kit:list': list,
  'kit:case': kase,
}
