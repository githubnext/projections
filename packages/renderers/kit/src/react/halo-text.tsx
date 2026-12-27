import type {SVGProps} from 'react'

/** The class of `HaloText`'s first pass, its halo: the text's stroke alone (kit `text.css`). */
export const haloTextHalo = 'pk-text-halo'
/** The class of `HaloText`'s second pass, its letters: the text's fill alone (kit `text.css`). */
export const haloTextInk = 'pk-text-ink'

const withClass = (className: string | undefined, pass: string) => (className ? `${className} ${pass}` : pass)

/**
 * SVG text on a halo: its stroke (the ground's color, in the caller's styles) under every letter, so the words read
 * over fills and break the lines they cross. `paint-order: stroke` can't do it: browsers paint stroke then fill per
 * run of glyphs, and along a `textPath`, or across `tspan`s, each glyph or span is a run of its own, so each one's halo
 * covers the edge of the letter before it. This draws the text twice instead, with the same props and children: a
 * copy with its stroke alone, hidden from assistive technology and never selected, then the text with its fill alone,
 * which keeps its `id` and is the one read. A `textPath` inside may refer to one path from both. An `opacity` fades the
 * two as one, in a group round them, so the halo never shows through the letters.
 */
export function HaloText({children, className, id, opacity, ...props}: SVGProps<SVGTextElement>) {
  const passes = (
    <>
      <text {...props} className={withClass(className, haloTextHalo)} aria-hidden="true">
        {children}
      </text>
      <text {...props} id={id} className={withClass(className, haloTextInk)}>
        {children}
      </text>
    </>
  )
  return opacity === undefined ? passes : <g opacity={opacity}>{passes}</g>
}
