// Where text may be cut or broken without splitting what a reader sees as one character. It reads the text's
// encoding, not what the text says.

const segmenter = new Intl.Segmenter(undefined, {granularity: 'grapheme'})

/**
 * The grapheme boundary rule: the offsets, in UTF-16 code units and ascending from 0 to `text.length`, at which `text`
 * may be cut or broken without splitting a grapheme (a surrogate pair such as an emoji, an emoji sequence, a letter and
 * its combining marks). A label drawn in runs is segmented whole, as a grapheme may span two runs (a letter in words
 * and its accent in code).
 */
export function graphemeBoundaries(text: string): number[] {
  return [...Array.from(segmenter.segment(text), segment => segment.index), text.length]
}
