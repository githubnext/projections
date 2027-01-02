// The blocks both views draw that the new view paints another background color (a striped list's row that the rows
// arriving above it move onto the other stripe): the page glide blends each from its old color to its new one on the
// glide's clock, as it moves, rather than switching it the moment the new view is drawn.
import {viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {glideKeyframes, percentWhole} from '../constants.js'
import {glideMixes} from '../glide-reveal.js'
import type {GlideItem} from '../scope-glide.js'

/** `old` blended `mix` of the way to `now`: exactly each at its end. */
function blend(old: string, now: string, mix: number): string {
  if (mix <= 0) return old
  else if (mix >= 1) return now
  else return `color-mix(in srgb, ${now} ${mix * percentWhole}%, ${old})`
}

/** A block both views draw that the new view paints another background color: the one it had, and the one it has. */
export interface Repaint {
  block: Element
  old: string
  now: string
}

/**
 * The blocks among `items` that both views draw and that the new view paints another background color than the old
 * view did (`backgrounds`), but for a block that moves itself.
 */
export function repaints(items: readonly GlideItem<Element>[], backgrounds: ReadonlyMap<Element, string>): Repaint[] {
  return items.flatMap(({key, was, own}) => {
    // A block that moves itself (`ownViewChange`) draws its own change, its color included.
    if (own || !was) return []
    const old = backgrounds.get(key)
    if (old === undefined) return []
    const now = getComputedStyle(key).backgroundColor
    if (now === old) return []
    else return [{block: key, old, now}]
  })
}

/**
 * The animations that blend each block repainted (`blocks`) from its old color to its new one over a glide `duration`
 * ms long: as far through as the glide is at each of its frames (`glideMixes`).
 */
export function paintAnimations(blocks: readonly Repaint[], duration: number): Animation[] {
  const mixes = glideMixes(duration)
  const timing = {duration, id: viewChangeAnimationId}
  return blocks.map(({block, old, now}) =>
    block.animate(
      mixes.map((mix, index) => ({offset: index / glideKeyframes, backgroundColor: blend(old, now, mix)})),
      timing,
    ),
  )
}
