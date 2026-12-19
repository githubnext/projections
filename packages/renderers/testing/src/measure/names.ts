// Which of an item's painted text draws its label (for the probe's `statusText`, see `in-view.ts`).
import {nameCoverage} from '../constants.js'

const unspaced = (text: string) => text.replaceAll(/\s+/gu, '')

/**
 * How much of `label` (its letters, spaces aside) a run of painted text draws: the length of every piece either side of
 * an ellipsis (`…`), found in the label in order, or 0 when one isn't.
 */
function coverage(drawn: string, label: string): number {
  let from = 0
  let covered = 0
  for (const piece of drawn.split('…').filter(Boolean)) {
    const at = label.indexOf(piece, from)
    if (at < 0) return 0
    from = at + piece.length
    covered += piece.length
  }
  return covered
}

/**
 * The runs that draw one of `labels`: of every unbroken sequence of the runs (`runs`, in document order) that draws
 * part of a label (`coverage`), the one that draws the most of it (of two that draw as much, the more letters), when
 * that is at least `nameCoverage` of it. A name broken into segments (`BreakableText`), wrapped onto lines or cut short
 * in an ellipsis is one sequence; a caption or a subtitle beside it is another, however much of its text the label
 * holds too.
 */
export function labelRuns(runs: readonly Text[], labels: readonly string[]): Text[] {
  let best: {from: number; to: number; share: number; covered: number} | undefined
  for (const label of labels.map(unspaced).filter(Boolean)) {
    for (let from = 0; from < runs.length; from++) {
      let drawn = ''
      for (const [offset, run] of runs.slice(from).entries()) {
        drawn += unspaced(run.data)
        const covered = coverage(drawn, label)
        const share = covered / label.length
        if (share === 0) break
        // A renamed title draws its new label whole as it draws part of its old one whole: the new label names it.
        if (!best || share > best.share || (share === best.share && covered > best.covered)) {
          best = {from, to: from + offset, share, covered}
        }
      }
    }
  }
  return best && best.share >= nameCoverage ? runs.slice(best.from, best.to + 1) : []
}
