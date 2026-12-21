// A diff card's parts as shapes: each tinted with its own change (`partPaths`).
import type {DiDiffUnit} from './diff-model.js'
import {diMetrics, halfHeight, halfWidth} from './geometry.js'

export type PartName = 'registration' | 'contract' | 'implementation' | 'whole'

/**
 * A diff card's parts partition its shape, so each is tinted with its own change: the registration is the lifetime
 * (at the kind line's right, or the lines it takes under it), the contract the rest of the kind line's rows and the
 * implementation everything below (and the contract's rows too, when it is registered as its own type).
 */
export function partPaths(card: DiDiffUnit, registered: boolean, inset = 0, footer = 0): Record<PartName, string> {
  const {registration, split} = card.text
  const top = -halfHeight
  // Each part's box, kept `inset` inside the card's sides and above its status band (`footer`), which is the card's own:
  // a part's tint never lies under the card's status.
  const [left, right, bottom] = [-halfWidth + inset, halfWidth - inset, top + card.height - Math.max(inset, footer)]
  const rect = (x: number, y: number, width: number, height: number) => {
    const [x0, y0] = [Math.max(x, left), Math.max(y, top + inset)]
    const [x1, y1] = [Math.min(x + width, right), Math.min(y + height, bottom)]
    return x1 > x0 && y1 > y0 ? `M${x0} ${y0}H${x1}V${y1}H${x0}Z` : ''
  }
  const besides = registered && registration.y === 0
  // The contract is the kind line's rows: beside the registration, above it, or (registered as its own type) all of them.
  const contractBox = () => {
    if (!registered) return rect(-halfWidth, top, diMetrics.width, split)
    if (besides) return rect(-halfWidth, top, diMetrics.width - registration.width, split)
    return rect(-halfWidth, top, diMetrics.width, registration.y)
  }
  const contract = contractBox()
  const implementation = rect(-halfWidth, top + split, diMetrics.width, card.height - split)
  return {
    registration: rect(registration.x - halfWidth, top + registration.y, registration.width, registration.height),
    contract,
    implementation,
    whole: contract + implementation,
  }
}
