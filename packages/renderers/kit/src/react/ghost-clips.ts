// How a scope switch's ghost is clipped as the old view clipped it (react/scope-ghosts.ts): it sits in copies that draw
// no box, so the boxes that clipped it are read from the old view and applied to it, beside any clip of its own.
import type {GlideBox} from '../scope-glide.js'
import type {GhostCapture} from './scope-ghosts.js'

/**
 * Where what `element` sat in clipped it (`captured.clips`), on screen: their old boxes, met, or none; and the nearest
 * of them, whose move the clip follows as the page glides (`holder`). Its ghost sits in copies that draw no box, so it
 * is clipped to this instead.
 */
export function clipOf(
  element: Element,
  captured: Pick<GhostCapture, 'parents' | 'boxes' | 'clips'>,
): {box: GlideBox; holder: Element} | undefined {
  let clip: GlideBox | undefined
  let holder: Element | undefined
  for (let each = captured.parents.get(element); each; each = captured.parents.get(each)) {
    const box = captured.clips.has(each) ? captured.boxes.get(each) : undefined
    if (!box) continue
    holder ??= each
    const [x, y] = [Math.max(box.x, clip?.x ?? box.x), Math.max(box.y, clip?.y ?? box.y)]
    const right = Math.min(box.x + box.width, clip ? clip.x + clip.width : Infinity)
    const bottom = Math.min(box.y + box.height, clip ? clip.y + clip.height : Infinity)
    clip = {x, y, width: Math.max(0, right - x), height: Math.max(0, bottom - y)}
  }
  return clip && holder ? {box: clip, holder} : undefined
}

/**
 * Where a moving ghost's mask is, `mix` of the way through the change, as it moves `x`, `y` px on screen from where it
 * was: its `mask-position`, so the clip of what held it moves with that, not with the ghost.
 */
export type MaskAt = (x: number, y: number, mix: number) => string

/**
 * Clips `ghost` to `clip`, on screen, read into its own px through `local` (from a point on screen to one from its
 * border box's corner, through its own transform): once it is drawn at its size. A ghost that `moves` (with its
 * neighbors, or into the fold that now presents it) is masked instead, and its mask's place as it moves is returned:
 * the clip moves as what made it does (`moved`, from where it was to where it is), not as the ghost does.
 */
export function clipTo(
  ghost: HTMLElement | SVGElement,
  clip: GlideBox,
  local: (x: number, y: number) => {x: number; y: number},
  moved?: {x: number; y: number},
): MaskAt | undefined {
  // The clip in the ghost's own px, through its own transform, from its border box's corner: the bounds of its four
  // corners, exact when the ghost is only scaled, and never short of the clip when it is rotated or skewed.
  const corners = [
    local(clip.x, clip.y),
    local(clip.x + clip.width, clip.y),
    local(clip.x, clip.y + clip.height),
    local(clip.x + clip.width, clip.y + clip.height),
  ]
  const [xs, ys] = [corners.map(({x}) => x), corners.map(({y}) => y)]
  const rect = {
    left: Math.min(...xs),
    top: Math.min(...ys),
    width: Math.max(...xs) - Math.min(...xs),
    height: Math.max(...ys) - Math.min(...ys),
  }
  const [width, height] = [Number.parseFloat(ghost.style.width) || 0, Number.parseFloat(ghost.style.height) || 0]
  const own = getComputedStyle(ghost)
  if (own.clipPath === 'none' && !moved) {
    const [top, left] = [Math.max(0, rect.top), Math.max(0, rect.left)]
    const [right, bottom] = [Math.max(0, width - rect.left - rect.width), Math.max(0, height - rect.top - rect.height)]
    ghost.style.clipPath = `inset(${top}px ${right}px ${bottom}px ${left}px)`
    return undefined
  }
  // Clipped already by its own clip, or moving: clipped to what held it by a mask, so both apply, and it can stay put.
  // The mask is the whole clip, past the ghost's own box, so a ghost that travels farther than its own size (with its
  // neighbors, in a list) is still inside it.
  const theirs = maskTo(ghost, rect)
  // How many of its own px a px on screen is, across and down.
  const origin = local(0, 0)
  const [across, down] = [local(1, 0).x - origin.x, local(0, 1).y - origin.y]
  const [hx, hy] = [moved?.x ?? 0, moved?.y ?? 0]
  return (x, y, mix) => `${rect.left - (x - hx * mix) * across}px ${rect.top - (y - hy * mix) * down}px${theirs ? `, ${theirs}` : ''}`
}

/** A comma-separated CSS list's items, split only at the commas outside parentheses. */
function listItems(value: string): string[] {
  const items: string[] = []
  let [depth, start] = [0, 0]
  for (let index = 0; index < value.length; index += 1) {
    const character = value.charAt(index)
    if (character === '(') depth += 1
    else if (character === ')') depth -= 1
    else if (character === ',' && depth === 0) {
      items.push(value.slice(start, index).trim())
      start = index + 1
    }
  }
  items.push(value.slice(start).trim())
  return items
}

/**
 * Masks `ghost` to `rect` (its own px from its border box's corner) as well as by any mask of its own: a layer on top
 * of its own, intersected with them (`mask-composite`), each of its layer properties' lists repeated to its layer count
 * first, as CSS repeats them. Returns its own layers' `mask-position` list, after ours: empty when it has none.
 */
function maskTo(ghost: HTMLElement | SVGElement, rect: {left: number; top: number; width: number; height: number}): string {
  const own = getComputedStyle(ghost)
  const ours: Record<string, string> = {
    'mask-image': 'linear-gradient(#000, #000)',
    'mask-size': `${rect.width}px ${rect.height}px`,
    'mask-position': `${rect.left}px ${rect.top}px`,
    'mask-repeat': 'no-repeat',
    'mask-origin': 'border-box',
    'mask-clip': 'border-box',
    'mask-mode': 'alpha',
    'mask-composite': 'intersect',
  }
  const image = own.getPropertyValue('mask-image')
  const layers = image === 'none' || image === '' ? 0 : listItems(image).length
  // Read before any is set: the computed style is live.
  const theirs = new Map(
    Object.keys(ours).map(property => {
      const items = listItems(own.getPropertyValue(property))
      return [property, Array.from({length: layers}, (_, index) => items[index % items.length] ?? '').join(', ')] as const
    }),
  )
  for (const [property, value] of Object.entries(ours)) {
    ghost.style.setProperty(property, layers ? `${value}, ${theirs.get(property) ?? ''}` : value)
  }
  return layers ? (theirs.get('mask-position') ?? '') : ''
}
