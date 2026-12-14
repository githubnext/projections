// The check that a dashed line or edge marks a removed item only (probe call `dashes`), and is drawn alone (`dashUnderlays`).
import type {DashUnderlay, UnremovedDash} from '../types.js'
import {presentations} from './accents.js'
import {limit, type Checks} from './support.js'

export const dashChecks: Pick<Checks, 'dashes-removed'> = {
  async 'dashes-removed'(driver, subject, {modes}) {
    const failures = new Map<string, {line: string; count: number}>()
    const fail = (where: string, line: string) => {
      const key = `${where}|${line.replaceAll(/\[data-entity-id="[^"]*"\]/gu, '').replaceAll(/[\d.]+px/gu, '')}`
      const found = failures.get(key)
      if (found) found.count += 1
      else failures.set(key, {line, count: 1})
    }
    for (const {where, load} of await presentations(driver, subject, modes)) {
      await load()
      await driver.measure('settle')
      for (const {element, property, dash} of await driver.measure<UnremovedDash[]>('dashes')) {
        fail(
          where,
          `${where}: ${element} draws a dashed ${property} (${dash}px dashes) but isn't marked removed: dashes mean removed, so draw it solid or dotted (dashes of 2px or less), or mark it removed (\`data-change="removed"\`)`,
        )
      }
      for (const {element, under} of await driver.measure<DashUnderlay[]>('dashUnderlays')) {
        fail(
          where,
          `${where}: ${under}'s stroke shows between the dashes of ${element}, drawn over it along the same outline: a dashed edge's gaps show the surface it edges, so leave the other stroke out there, or fade it out as the dashes fade in`,
        )
      }
    }
    const lines = [...failures.values()].map(({line, count}) => (count > 1 ? `${line} (${count} like it)` : line))
    return lines.length > limit ? [...lines.slice(0, limit), `… and ${lines.length - limit} more.`] : lines
  },
}
