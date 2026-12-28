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

/**
 * The animations that blend each block among `items` that both views draw from the background color the old view
 * painted it (`backgrounds`) to the one the new view paints it, over a glide `duration` ms long: as far through as the
 * glide is at each of its frames (`glideMixes`). None for a block whose color stays.
 */
export function paintAnimations(
  items: readonly GlideItem<Element>[],
  backgrounds: ReadonlyMap<Element, string>,
  duration: number,
): Animation[] {
  const mixes = glideMixes(duration)
  const timing = {duration, id: viewChangeAnimationId}
  return items.flatMap(({key, was}) => {
    const old = was && backgrounds.get(key)
    if (!old) return []
    const now = getComputedStyle(key).backgroundColor
    if (now === old) return []
    const keyframes = mixes.map((mix, index) => ({offset: index / glideKeyframes, backgroundColor: blend(old, now, mix)}))
    return [key.animate(keyframes, timing)]
  })
}
