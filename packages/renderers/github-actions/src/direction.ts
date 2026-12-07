// Which way the workflow runs: left to right, as github.com draws a run, where that fits the stage across at a readable
// size, else top to bottom where that does.
import {fitScale, openingZoom} from '@githubnext/projections-renderer-kit'

/** Left to right (`'horizontal'`, a column per stage of the needs) or top to bottom (`'vertical'`, a row per stage). */
export type Orientation = 'horizontal' | 'vertical'

/**
 * How wide a drawing `width` units wide opens on a stage `stage` px wide, CSS px, with `padding` px at each side: at the
 * scale that fits its width, or at the text floor `floor` (see `useOpeningFloor`; 0 when it has no text) where that
 * fit would draw its smallest text smaller, as the kit's stage zoom opens it (`openingZoom`). Its height never matters:
 * a drawing taller than the stage opens across it and scrolls down.
 */
export function openingWidth(width: number, stage: number, padding: number, floor: number): number {
  const {widthFirst} = fitScale({width, height: 1}, {width: stage, height: Number.POSITIVE_INFINITY}, {padding})
  return width * widthFirst * openingZoom(widthFirst, floor)
}

/** Whether a drawing `width` units wide opens with all of it in view across a stage `stage` px wide (see `openingWidth`). */
export function fitsAcross(width: number, stage: number, padding: number, floor: number): boolean {
  return openingWidth(width, stage, padding, floor) <= Math.max(0, stage - 2 * padding) + 0.5
}

/**
 * The way a workflow runs on a stage `stage` px wide, given how wide it draws each way (`widths`, units): left to
 * right where that opens with every column in view (`fitsAcross`), as github.com draws a run; else top to bottom where
 * that does, rather than opening at the text floor with the first stages past the stage's edge; else whichever is
 * narrower, so the view pans across as little as it can. Left to right until the stage has been measured.
 */
export function direction(widths: Record<Orientation, number>, stage: number, padding: number, floor: number): Orientation {
  if (stage <= 0 || fitsAcross(widths.horizontal, stage, padding, floor)) return 'horizontal'
  if (fitsAcross(widths.vertical, stage, padding, floor)) return 'vertical'
  return widths.vertical < widths.horizontal ? 'vertical' : 'horizontal'
}
