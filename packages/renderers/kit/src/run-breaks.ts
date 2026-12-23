// Where a word set whole may still break, in a changed value (`BreakableText` with `cut` false, as `ValueChange` draws one).
import {outsideHashes} from './hash.js'

const wordCharacter = /[\p{L}\p{N}]/u
const separator = /[_./\-,:]/u
const digit = /\p{N}/u
const opening = /[([<]/u
const closing = /[)\]]/u

/**
 * Where a word (a segment of `textSegments`, trimmed) longer than its line may still break, besides where `textBreaks`
 * breaks text: before or after punctuation that is no separator (`www|` `mobile)` `\.)` `?` `(?:` in a pattern), as
 * the `text-breaks` check allows. Never between two letters or digits, before a separator (a line breaks after one, as
 * `textBreaks` breaks it), inside a number or version (`3.11`), right after an opening bracket or right before a
 * closing one, nor inside an opaque hash (the hash rule).
 */
export function runBreaks(word: string): number[] {
  const breaks: number[] = []
  for (let index = 1; index < word.length; index++) {
    const previous = word.charAt(index - 1)
    const current = word.charAt(index)
    const bracketed = opening.test(previous) || closing.test(current)
    const number = previous === '.' && digit.test(word.charAt(index - 2)) && digit.test(current)
    const inWord = wordCharacter.test(previous) && wordCharacter.test(current)
    if (!bracketed && !separator.test(current) && !number && !inWord) breaks.push(index)
  }
  return breaks.filter(outsideHashes(word))
}
