// The change arrow's glyph, framework-free: the one shaft and arrowhead every change arrow draws (`ChangeArrow` in
// HTML; an SVG renderer's own, with `changeArrowPaths`), so a straight arrow (→) and one that turns down then across
// (↳) end in the same head.
import {changeArrowHeadReach, changeArrowStroke, changeArrowWidth} from './constants.js'

/**
 * The glyph's box and where its shaft runs: `width` across, `height` down (the arrowhead's, ink included), the shaft
 * centered in it at `center`, and the stroke's width. The arrowhead's tip, with its round join, reaches the box's right
 * edge, so the room after the box is the room after the ink.
 */
export const changeArrowGlyph = {
  width: changeArrowWidth,
  height: 2 * changeArrowHeadReach + 2 * changeArrowStroke,
  center: changeArrowHeadReach + changeArrowStroke,
  /**
   * `center` under its earlier, UK spelling.
   *
   * @deprecated Use `center` (deprecations: renderer-uk-names).
   */
  centre: changeArrowHeadReach + changeArrowStroke,
  stroke: changeArrowStroke,
} as const

/**
 * The change arrow's shaft and head as SVG path data, its shaft along `y` (its centre line) from `x` to the arrowhead's
 * tip, the glyph's `width` across. Draw both with `stroke` `changeArrowGlyph.stroke`, no fill, a round join and a butt
 * cap. `from` starts the shaft further in (an arrow that turns down into it draws its corner there).
 */
export function changeArrowPaths(x: number, y: number, from = 0): {shaft: string; head: string} {
  const tip = x + changeArrowWidth - changeArrowStroke / 2
  const back = tip - changeArrowHeadReach
  return {
    shaft: `M${x + from} ${y}H${tip}`,
    head: `M${back} ${y - changeArrowHeadReach}L${tip} ${y}L${back} ${y + changeArrowHeadReach}`,
  }
}
