// The check that a single extraction reserves no room for change status (probe call `statusRoom`).
import type {StageSubject} from '../../types.js'
import type {CheckDriver} from '../catalog.js'
import {limit, type Checks} from '../support.js'

/** The extraction a subject presents alone: a comparison's After, as a host shows its current state. */
export function extractionOf(subject: StageSubject): StageSubject {
  return subject.mode === 'comparison' ? {mode: 'extraction', extraction: subject.after} : subject
}

export const statusRoomChecks: Pick<Checks, 'extraction-status'> = {
  async 'extraction-status'(driver: CheckDriver, subject: StageSubject, {phoneWidth}) {
    const found = new Map<string, {line: string; count: number}>()
    for (const width of [undefined, phoneWidth]) {
      await driver.load(extractionOf(subject), {progress: 1, ...(width !== undefined ? {width} : {})})
      await driver.measure('settle')
      const at = width === undefined ? 'At full width' : `At ${width}px`
      for (const element of await driver.measure<string[]>('statusRoom')) {
        const key = `${width ?? 'full'} ${element.replaceAll(/\[data-entity-id="[^"]*"\]/gu, '')}`
        const seen = found.get(key)
        if (seen) seen.count += 1
        else {
          found.set(key, {
            count: 1,
            line: `${at}, in a single extraction, ${element} reserves room for a change status it can never show, blank in every such item. Reserve status room only in a comparison (the kit's EntityCard and Group do, whatever change they are given; pass DataTable comparing={props.comparing}).`,
          })
        }
      }
    }
    const lines = [...found.values()].map(({line, count}) => (count > 1 ? `${line} (${count} like it)` : line))
    return lines.length > limit ? [...lines.slice(0, limit), `… and ${lines.length - limit} more.`] : lines
  },
}
