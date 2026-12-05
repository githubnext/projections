import {keyed} from '@githubnext/projections-renderer-sdk/presentation'
import {Fragment} from 'react'
import {textSegments} from '../wrap.js'

/** Segments at least this long are set whole, cut with an ellipsis where a line is narrower (see `BreakableText`). */
const longSegment = 12

/**
 * Where a line may break: a zero-width space the stylesheet draws (`pk-wbr`). Unlike `<wbr>`, which Chromium breaks at
 * even under `white-space: nowrap`, it breaks only where the text may wrap, and it adds nothing to the text's content.
 */
function Break() {
  return <span className="pk-wbr" />
}

/** Text ending where a line may break after it: in a space or one of `, . _ / - :`. */
const endsInBreak = /[_./\-,:\s]$/u

/**
 * Data text (an identifier, a path, a value) that wraps in HTML only where the kit's `wrapText` breaks it: a break
 * opportunity (`pk-wbr`) after each space or `, . _ / - :` and before a capital inside a camelCase name (`textSegments`), and nowhere inside a
 * word. Its element (`pk-breakable`) turns off breaking anywhere else, and a long segment is set whole
 * (`pk-unbreakable`): where a line is too narrow for it, it ends in an ellipsis and its title has the whole text. Text
 * that is one run of a longer value (a changed run of a signature) ends in a break opportunity when the value may break after it.
 */
export function BreakableText({text}: {text: string}) {
  const segments = textSegments(text)
  const trailing = endsInBreak.test(text) ? <Break /> : null
  if (!text) return text
  if (segments.length <= 1 && text.length < longSegment) {
    // Still in its element: the text around it may allow breaking anywhere (`overflow-wrap: anywhere`).
    return (
      <span className="pk-breakable">
        {text}
        {trailing}
      </span>
    )
  }
  return (
    <span className="pk-breakable">
      {keyed(segments, segment => segment).map(([key, segment], index) => (
        <Fragment key={key}>
          {index > 0 && <Break />}
          {segment.length >= longSegment ? (
            <span className="pk-unbreakable" title={text}>
              {segment}
            </span>
          ) : (
            segment
          )}
        </Fragment>
      ))}
      {trailing}
    </span>
  )
}
