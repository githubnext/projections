// Where a word set whole may still break, in a changed value (`BreakableText` with `cut` false, as `ValueChange` draws one).
import {graphemeBoundaries} from './graphemes.js'
import {outsideHashes} from './hash.js'

/** A grapheme holding a letter or digit, its combining marks included (`é` as `e` and U+0301). */
const wordCharacter = /[\p{L}\p{N}]/u
const separator = /^[_./\-,:]$/u
const digit = /^\p{N}$/u
const opening = /^[([<]$/u
const closing = /^[)\]]$/u

/**
 * Where a word (a segment of `textSegments`, trimmed) longer than its line may still break, besides where `textBreaks`
 * breaks text: before or after punctuation that is no separator (`www|` `mobile)` `\.)` `?` `(?:` in a pattern), as
 * the `text-breaks` check allows. Read a grapheme at a time (`graphemeBoundaries`), so it never breaks inside an emoji,
 * a letter and its combining marks, or a letter outside the Basic Multilingual Plane. Never between two letters or
 * digits, before a separator (a line breaks after one, as `textBreaks` breaks it), inside a number or version
 * (`3.11`), right after an opening bracket or right before a closing one, nor inside an opaque hash (the hash rule).
 */
export function runBreaks(word: string): number[] {
  const bounds = graphemeBoundaries(word)
  const graphemes = bounds.slice(1).map((end, index) => word.slice(bounds[index], end))
  const breaks: number[] = []
  for (let index = 1; index < graphemes.length; index++) {
    const previous = graphemes[index - 1] ?? ''
    const current = graphemes[index] ?? ''
    const bracketed = opening.test(previous) || closing.test(current)
    const number = previous === '.' && digit.test(graphemes[index - 2] ?? '') && digit.test(current)
    const inWord = wordCharacter.test(previous) && wordCharacter.test(current)
    if (!bracketed && !separator.test(current) && !number && !inWord) breaks.push(bounds[index] ?? 0)
  }
  return breaks.filter(outsideHashes(word))
}
