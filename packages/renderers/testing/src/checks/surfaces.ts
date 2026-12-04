// The check that a renderer draws its edges, bands and labels with the kit's marked primitives, so the checks that read
// those markers see them (probe call `surfaces`).
import type {SurfaceReport} from '../types.js'
import {Passed, limit, primaryMode, type Checks} from './support.js'

const what = {
  edge: "a line outside the kit's routes and cards: draw a relationship with the kit's graph canvas, which marks its route",
  band: "a band of text across its unit outside the kit's primitives: use the kit's `EntityCard`, `Group` or `ChangeFooter`, which mark their bands",
  label: "text on a chip or pill outside the kit's `pk-label`: use the kit's `Chip`, or set the text in `pk-label`",
} as const

export const surfaceChecks: Pick<Checks, 'unchecked-surfaces'> = {
  async 'unchecked-surfaces'(driver, subject, {modes}) {
    const views =
      subject.mode === 'comparison' && modes.includes('diff')
        ? [
            {where: 'In the diff', options: {progress: 1, comparisonMode: 'diff' as const}},
            {where: 'At the end', options: {progress: 1, ...primaryMode(subject, modes)}},
          ]
        : [{where: 'At the end', options: {progress: 1, ...primaryMode(subject, modes)}}]
    const failures = new Map<string, string>()
    const exempt = new Set<string>()
    for (const {where, options} of views) {
      await driver.load(subject, options)
      await driver.measure('settle')
      const report = await driver.measure<SurfaceReport>('surfaces')
      for (const line of report.invalid) failures.set(line, line)
      for (const {kind, element, unit} of report.unchecked) {
        const key = `${kind}|${element}|${unit ?? ''}`
        if (failures.has(key)) continue
        const place = unit ? ` in ${unit}` : ''
        failures.set(key, `${where}, ${element}${place} draws ${what[kind]}, or declare it in \`uncheckedSurfaces\` with the reason`)
      }
      for (const {element, selector, reason} of report.exempt) exempt.add(`Exempt (${selector}): ${element}: ${reason}`)
    }
    const lines = [...failures.values()]
    if (!lines.length && exempt.size) throw new Passed([...exempt].slice(0, limit))
    return lines.length > limit ? [...lines.slice(0, limit), `… and ${lines.length - limit} more.`] : lines
  },
}
