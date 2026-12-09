// The one place the visual baseline (`visual.mjs`) excuses a difference beyond its raster noise: the anti-aliased
// pixels of a nested renderer frame's rounded corners (the gallery's examples). Chromium's software raster clips a
// nested frame to its rounded corners a little differently from one browser launch to the next, though each run draws
// it the same in every screenshot it takes; those few pixels differ by up to three levels, the same frame drawn by the
// same code (2026-12-09: three runs of `tools visual-diff` of main against itself, 1–3 such pixels a run). It imports
// nothing, so `tools visual-diff`'s tests read it without a browser.

/**
 * The most a channel may differ, in levels of 255, at a nested frame's rounded corner and still count as the same
 * picture. Observed up to 3; a change to what is drawn there (a border's color, the corner's radius) moves far more.
 */
export const nestedCornerNoiseLevels = 4

/** How far outside a corner's own square, in pixels, its anti-aliasing reaches: the edge pixel it straddles. */
export const cornerBleed = 1

/**
 * The squares in which a rounded corner of each nested frame is anti-aliased, as half-open pixel boxes: from the corner
 * `radius` (rounded up) inward, and `cornerBleed` outward.
 */
export function cornerZones(rects) {
  return rects.flatMap(({x, y, width, height, radius}) => {
    const reach = Math.ceil(radius) + cornerBleed
    const left = Math.floor(x) - cornerBleed
    const top = Math.floor(y) - cornerBleed
    const right = Math.ceil(x + width) + cornerBleed
    const bottom = Math.ceil(y + height) + cornerBleed
    const horizontal = [
      [left, left + reach],
      [right - reach, right],
    ]
    const vertical = [
      [top, top + reach],
      [bottom - reach, bottom],
    ]
    return horizontal.flatMap(([x0, x1]) => vertical.map(([y0, y1]) => ({left: x0, top: y0, right: x1, bottom: y1})))
  })
}

/** Whether both captures drew the same rounded nested frames, in the same places. */
export function sameNestedFrames(before, after) {
  return before.length > 0 && JSON.stringify(before) === JSON.stringify(after)
}

/**
 * Whether every changed pixel of a frame (`[x, y, levels]`, its largest channel difference) is a nested frame's corner
 * noise: both sides drew the same rounded nested frames, and each pixel is in one of their corner zones and differs by
 * at most `nestedCornerNoiseLevels`. A frame whose pixel list was cut short (`complete` false) never is.
 */
export function onlyNestedCornerNoise({changes, complete}, before, after) {
  if (!complete || changes.length === 0 || !sameNestedFrames(before, after)) return false
  const zones = cornerZones(after)
  const inZone = (x, y) => zones.some(zone => x >= zone.left && x < zone.right && y >= zone.top && y < zone.bottom)
  return changes.every(([x, y, levels]) => levels <= nestedCornerNoiseLevels && inZone(x, y))
}
