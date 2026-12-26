// Sentence splitters made from the libraries that split prose into sentences: an nlcst parser (`nlcstSplitter`, the
// parsers behind unified's retext: `parse-english`, `parse-latin`, `parse-dutch`) or a sentence segmenter
// (`segmenterSplitter`, `Intl.Segmenter`). Each wrapper takes the library as you import it and returns a
// `SentenceSplitter`, so nothing is recognised by its shape: what a wrapper is given, it reads one way, and throws a
// `TypeError` for anything else. Another library is one more wrapper here.
import type {SentenceSplitter} from './passage.js'

/**
 * An nlcst parser, such as `new ParseEnglish()` from `parse-english`: its `parse(text)` returns an nlcst tree (a
 * `RootNode` of `ParagraphNode`s of `SentenceNode`s, each with its position), as retext's parsers do.
 */
export interface NlcstParser {
  /** Parses a passage into an nlcst tree. */
  parse: (text: string) => unknown
}

/** An nlcst parser's class, such as `ParseEnglish` from `parse-english`, `ParseLatin` or `ParseDutch`. */
export type NlcstParserClass = new () => NlcstParser

/**
 * A sentence segmenter, such as `new Intl.Segmenter('en', {granularity: 'sentence'})`: its `segment(text)` yields each
 * sentence with the offset it starts at (`index`), and its `resolvedOptions()` says it segments sentences.
 */
export interface SentenceSegmenter {
  /** The passage's segments, each with the offset it starts at. */
  segment: (text: string) => Iterable<{index: number}>
  /** What it segments: `sentence` for sentences. */
  resolvedOptions: () => {granularity: string}
}

const rootType = 'RootNode'
const paragraphType = 'ParagraphNode'
const sentenceType = 'SentenceNode'
const sentenceGranularity = 'sentence'
/** What else nlcst puts in a root, beside paragraphs and sentences: none of it ends a sentence. */
const otherRootTypes: ReadonlySet<unknown> = new Set([
  'PunctuationNode',
  'SourceNode',
  'SymbolNode',
  'TextNode',
  'WhiteSpaceNode',
  'WordNode',
])
/** What else nlcst puts in a paragraph, beside sentences: none of it ends a sentence. */
const otherParagraphTypes: ReadonlySet<unknown> = new Set(['SourceNode', 'WhiteSpaceNode'])

/** Each nlcst parser, or parser class, already wrapped, so a class is constructed once and each gives one splitter. */
const nlcstSplitters = new WeakMap<NlcstParser | NlcstParserClass, SentenceSplitter>()
/** Each segmenter already wrapped, so each gives one splitter. */
const segmenterSplitters = new WeakMap<SentenceSegmenter, SentenceSplitter>()

const isObject = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null

/** What a value is, as an error names it. */
const typeOf = (value: unknown): string => (value === null ? 'null' : typeof value)

/** An nlcst parent node's children, or a `TypeError`: the parser returned something other than nlcst. */
function childrenOf(node: unknown, type: string): unknown[] {
  const children: unknown = isObject(node) && node.type === type ? node.children : undefined
  if (!Array.isArray(children)) {
    throw new TypeError(
      `nlcstSplitter's parser must return an nlcst tree (a RootNode of ParagraphNodes of SentenceNodes), but returned a node where a ${type} with children belongs`,
    )
  }
  return children
}

/** Where an nlcst node ends (`position.end.offset`), if it says. */
function endOffset(node: Record<string, unknown>): unknown {
  const position = node.position
  const end = isObject(position) ? position.end : undefined
  return isObject(end) ? end.offset : undefined
}

/** Where a sentence ends, or a `TypeError` for one without its position. */
function sentenceEnd(sentence: Record<string, unknown>): number {
  const end = endOffset(sentence)
  if (typeof end !== 'number') {
    throw new TypeError(`nlcstSplitter's parser must give each ${sentenceType} its position (position.end.offset)`)
  }
  return end
}

/** A `TypeError` for a node nlcst doesn't put where the parser put it. */
function unexpected(node: unknown, parent: string): TypeError {
  const type = isObject(node) ? String(node.type) : typeOf(node)
  return new TypeError(`nlcstSplitter's parser must return an nlcst tree, but a ${parent} holds a ${type}, which nlcst doesn't put there`)
}

/**
 * Where each sentence of an nlcst tree ends, in order: those in its paragraphs, and any directly in the root. A node nlcst
 * doesn't put where it is throws a `TypeError`, so a tree of another shape is never read as one with no sentences.
 */
function* sentenceEnds(tree: unknown): Generator<number> {
  for (const node of childrenOf(tree, rootType)) {
    if (isObject(node) && node.type === sentenceType) yield sentenceEnd(node)
    else if (isObject(node) && node.type === paragraphType) {
      for (const child of childrenOf(node, paragraphType)) {
        if (isObject(child) && child.type === sentenceType) yield sentenceEnd(child)
        else if (!isObject(child) || !otherParagraphTypes.has(child.type)) throw unexpected(child, paragraphType)
      }
    } else if (!isObject(node) || !otherRootTypes.has(node.type)) throw unexpected(node, rootType)
  }
}

/** Whether a value is a parser: an object with a `parse` method. */
const isParser = (value: unknown): value is NlcstParser => isObject(value) && typeof value.parse === 'function'

/**
 * Whether a function can be called with `new` (a class, or a `function`), found without calling it: an arrow function
 * or a generator function can't, so neither is ever taken for a parser's class.
 */
function constructible(value: NlcstParserClass): boolean {
  try {
    Reflect.construct(Object, [], value)
    return true
  } catch {
    return false
  }
}

/**
 * The parser an nlcst parser's class makes (its `parse` a method or a field), or the parser given; a `TypeError` for
 * anything else.
 */
function parserOf(parser: NlcstParser | NlcstParserClass): NlcstParser {
  if (typeof parser !== 'function') {
    if (isParser(parser)) return parser
  } else if (constructible(parser)) {
    const made: unknown = new parser()
    if (isParser(made)) return made
  }
  throw new TypeError(
    `nlcstSplitter takes an nlcst parser's class (such as ParseEnglish from parse-english) or a parser (new ParseEnglish()), not ${describe(parser)}`,
  )
}

/** A value that isn't an nlcst parser, as an error names it. */
function describe(value: NlcstParser | NlcstParserClass): string {
  if (typeof value === 'function' && constructible(value)) return 'a class whose instances have no parse method'
  if (typeof value === 'function') return "a function that isn't a class"
  if (isObject(value)) return 'an object without a parse method'
  return typeOf(value)
}

/**
 * A `SentenceSplitter` from an nlcst parser: the parsers behind unified's retext (`parse-english`, `parse-latin`,
 * `parse-dutch`), each sentence's end a boundary. Pass the parser's class for its defaults, or a parser you configured
 * (such as one with its `tokenize*Plugins` changed). The parser is a dependency of your renderer, not the SDK's.
 *
 * ```tsx
 * import {ParseEnglish} from 'parse-english'
 *
 * <PassageDiff before={was} after={now} sentenceSplitter={nlcstSplitter(ParseEnglish)} />
 * ```
 *
 * A class is constructed once, with no arguments. The same argument always gives the same splitter, so it can be
 * written inline, as above, without `PassageDiff` comparing its passages again on every render. An empty passage isn't
 * parsed. Throws a `TypeError` for anything but an nlcst parser or its class, and, when splitting, for a tree that isn't
 * nlcst: a `RootNode` of `ParagraphNode`s of `SentenceNode`s, each with `position.end.offset`.
 */
export function nlcstSplitter(parser: NlcstParser | NlcstParserClass): SentenceSplitter {
  let splitter = nlcstSplitters.get(parser)
  if (!splitter) {
    const made = parserOf(parser)
    // `parse-latin` parses the text it was made with when given none, so an empty passage isn't parsed.
    splitter = text => (text ? sentenceEnds(made.parse(text)) : [])
    nlcstSplitters.set(parser, splitter)
  }
  return splitter
}

/**
 * A `SentenceSplitter` from a sentence segmenter, such as `new Intl.Segmenter('en', {granularity: 'sentence'})` in the
 * passage's locale: each sentence's start a boundary.
 *
 * ```tsx
 * const english = new Intl.Segmenter('en', {granularity: 'sentence'})
 *
 * <PassageDiff before={was} after={now} sentenceSplitter={segmenterSplitter(english)} />
 * ```
 *
 * The same segmenter always gives the same splitter. Throws a `TypeError` for a segmenter of anything but sentences
 * (its `resolvedOptions().granularity` isn't `sentence`), and, when splitting, for a segment without an `index`.
 */
export function segmenterSplitter(segmenter: SentenceSegmenter): SentenceSplitter {
  let splitter = segmenterSplitters.get(segmenter)
  if (!splitter) {
    if (!isObject(segmenter) || typeof segmenter.segment !== 'function' || typeof segmenter.resolvedOptions !== 'function') {
      throw new TypeError(
        `segmenterSplitter takes a sentence segmenter (such as new Intl.Segmenter('en', {granularity: '${sentenceGranularity}'})), not ${typeOf(segmenter)}`,
      )
    }
    const granularity = segmenter.resolvedOptions().granularity
    if (granularity !== sentenceGranularity) {
      throw new TypeError(
        `segmenterSplitter takes a segmenter of sentences (granularity '${sentenceGranularity}'), not of '${granularity}'`,
      )
    }
    splitter = function* (text) {
      for (const segment of segmenter.segment(text)) {
        const index: unknown = isObject(segment) ? segment.index : undefined
        if (typeof index !== 'number') throw new TypeError("segmenterSplitter's segmenter must give each segment its index")
        yield index
      }
    }
    segmenterSplitters.set(segmenter, splitter)
  }
  return splitter
}
