// The check that change status is drawn with the kit's change icons, never a text character (probe call `statusGlyphs`).
import type {ComparisonMode} from '@githubnext/projections-renderer-sdk/protocol'
import type {StageSubject, StatusGlyph, StatusGlyphProblem} from '../../types.js'
import type {CheckDriver} from '../catalog.js'
import {Skip, limit, progressModes, type Checks} from '../support.js'

/** What each problem breaks, and what to draw instead. */
const remedies: Record<StatusGlyphProblem, string> = {
  'before-word':
    "draws a text glyph before its status word, which reads as a change of the word (a − before Removed reads as removed was removed): draw the kit's change icon (`statusIcons`, as `StatusPart.icon`) beside the word instead",
  alone:
    "draws a change's status as a text glyph alone: draw the kit's change icon (`statusIcons`) instead, its bare variant as a mark beside what changed (`ChangeSign`), with the change in words for assistive technology",
  'before-value':
    "marks what changed with a text sign: draw the kit's change icon (`statusIcons`) in its bare variant before it instead (`ChangeSign`), or no mark where a quantity says the change (+9 lines)",
  count:
    "draws a tilde before a count, which reads as about that many: draw the kit's modified icon (`statusIcons.modified`) in its bare variant beside the count instead",
  'filled-mark':
    'draws a change icon as a filled, circled badge where it marks what changed, outside a status: draw its bare variant (`variant="bare"`, the kit\'s `ChangeSign`), the same glyph not encircled, and keep the badge for status beside its word',
}

/** One finding as a line. */
export function statusGlyphLine(where: string, {element, text, problem}: StatusGlyph): string {
  const shown = problem === 'filled-mark' ? `the ${text} icon filled` : `"${text}"`
  return `${where}, ${element} shows ${shown}: it ${remedies[problem]}.`
}

/**
 * Where status is drawn: the diff, and the comparison as a host plays it with highlighting at its last step's end (where
 * every change is emphasized), or each held pane with highlighting where it has no animation.
 */
async function* views(driver: CheckDriver, subject: StageSubject, modes: readonly ComparisonMode[]): AsyncGenerator<string> {
  if (modes.includes('diff')) {
    await driver.load(subject, {progress: 1, comparisonMode: 'diff'})
    yield 'In the diff'
  }
  if (modes.includes('animated')) {
    const state = await driver.load(subject, {progress: 0, comparisonMode: 'animated'})
    const ends = state.steps.filter(end => end > 0 && end < 1)
    const at = ends.at(-1) ?? 1 / 2
    await driver.seek(at, {highlighting: 1})
    yield `At progress ${at} with highlighting`
  } else if (modes.some(mode => progressModes.includes(mode))) {
    for (const pane of ['before', 'after'] as const) {
      await driver.load(subject, {progress: pane === 'before' ? 0 : 1, highlighting: 1, pane})
      yield `In the ${pane === 'before' ? 'Before' : 'After'} pane with highlighting`
    }
  }
}

export const statusGlyphChecks: Pick<Checks, 'status-glyphs'> = {
  async 'status-glyphs'(driver: CheckDriver, subject: StageSubject, {modes}) {
    if (subject.mode !== 'comparison') throw new Skip('Single extractions show no change status.')
    const found = new Map<string, {line: string; count: number}>()
    for await (const where of views(driver, subject, modes)) {
      await driver.measure('settle')
      for (const glyph of await driver.measure<StatusGlyph[]>('statusGlyphs')) {
        // Like findings of like elements count once: the same glyph drawn the same way in another item.
        const key = `${glyph.problem} ${glyph.text} ${glyph.element.replaceAll(/\[data-entity-id="[^"]*"\]/gu, '')}`
        const seen = found.get(key)
        if (seen) seen.count += 1
        else found.set(key, {line: statusGlyphLine(where, glyph), count: 1})
      }
    }
    const lines = [...found.values()].map(({line, count}) => (count > 1 ? `${line} (${count} like it)` : line))
    if (lines.length <= limit) return lines
    return [...lines.slice(0, limit), `… and ${lines.length - limit} more.`]
  },
}
