// The check that text of several lines in a change region, or a row or band, keeps room from its edges (probe call `insets`).
import type {FlushText} from '../types.js'
import {limit, primaryMode, type Checks} from './support.js'

export const insetChecks: Pick<Checks, 'region-insets'> = {
  async 'region-insets'(driver, subject, {modes, phoneWidth}) {
    if (subject.mode !== 'comparison') return []
    const found = new Map<string, {line: string; count: number}>()
    const where = primaryMode(subject, modes).comparisonMode === 'diff' ? 'In the diff' : 'At progress 1'
    for (const width of [undefined, phoneWidth]) {
      await driver.load(subject, {progress: 1, reuse: true, ...primaryMode(subject, modes), ...(width !== undefined ? {width} : {})})
      await driver.measure('settle')
      for (const {element, side, gap} of await driver.measure<FlushText[]>('insets')) {
        const at = width === undefined ? where : `${where} at ${width}px`
        const line = `${at}, ${element}'s lines of text are drawn ${gap}px from its ${side} edge: pad a region or row that holds several lines, or set its text as a label (the kit's \`pk-label\` and \`RelationshipItem\` do)`
        const key = `${side} ${element.replaceAll(/\[data-entity-id="[^"]*"\]/gu, '')}`
        const seen = found.get(key)
        if (seen) seen.count += 1
        else found.set(key, {line, count: 1})
      }
    }
    const lines = [...found.values()].map(({line, count}) => (count > 1 ? `${line} (${count} like it)` : line))
    return lines.length > limit ? [...lines.slice(0, limit), `… and ${lines.length - limit} more.`] : lines
  },
}
