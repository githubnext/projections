// The change marks the summary bars set before each change count (`ChangeMark`): the change's status icon, the kit's
// `statusIcons`, in its bare variant (not encircled), never a text or text-like `+`, `−` or `~`
// (packages/renderers/README.md#change-marks).
import {createElement, type ReactNode} from 'react'
import {changeMarkBox, changeMarkGap, changeMarkRise} from './constants.js'
import {iconMaskStyle} from './icons.js'
import type {SummaryDelta} from './summary.js'

/**
 * `change`'s mark to set before a change count inside the count's text: its status icon (`added`, `removed` or
 * `modified`), its bare glyph, not encircled, as the renderers mark what changed (`bareIconValues`), in the text's
 * color, `changeMarkBox` pixels square. It takes no height in the line: its box's center is a whole `changeMarkRise`
 * pixels above the baseline, about the text's mid-cap, so the count keeps its baseline and the icon its whole pixels,
 * and its ink is 2px from the count (`changeMarkGap`). Hidden from assistive technology, which hears the count's words
 * (`summaryDeltaWords`).
 */
export function ChangeMark({change}: {change: SummaryDelta}): ReactNode {
  const icon = createElement('span', {
    style: {
      position: 'absolute',
      left: 0,
      bottom: changeMarkRise - changeMarkBox / 2,
      width: changeMarkBox,
      height: changeMarkBox,
      backgroundColor: 'currentColor',
      ...iconMaskStyle(change, 'bare'),
    },
  })
  return createElement(
    'span',
    {
      'aria-hidden': 'true',
      'data-change-mark': change,
      'data-icon': change,
      style: {display: 'inline-block', position: 'relative', width: changeMarkBox, height: 0, marginInlineEnd: changeMarkGap},
    },
    icon,
  )
}
