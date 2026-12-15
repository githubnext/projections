// The check that a changed value a renderer draws reads as a value: never serialized JSON, never a structure past a line.
import type {Extraction} from '@githubnext/projections-schemas'
import {Skip, limit, type Checks} from '../support.js'
import {requireDiff} from './diff.js'
import {changeValueLength, changeValueQuoted} from '../../constants.js'

/** The sides of a drawn change, split at its arrows: `old → new`, or the new one under the old (`↳`). */
const sides = (text: string) => text.split(/\s*[→↳]\s*/u).filter(side => side !== '')

/** Whether a parsed JSON value holds a list or an object inside another. */
const nested = (value: unknown): boolean =>
  typeof value === 'object' && value !== null && Object.values(value).some(item => typeof item === 'object' && item !== null)

/** Whether a parsed JSON value is or holds an object, whose quoted keys (`"cpu":`) are JSON's tell. */
const holdsObject = (value: unknown): boolean =>
  typeof value === 'object' && value !== null && (!Array.isArray(value) || value.some(holdsObject))

/**
 * Why a drawn value reads as serialized JSON, if it does: it starts as JSON of an object, alone or in a list (`{"`,
 * `[{"`, whole or cut), or it is JSON holding a list or an object inside another that is compact (`[[1,2]]`) or holds
 * an object (`{ "mode": { "fast": true } }`). A spaced list of lists (`[[1, 2], [3]]`) reads as a literal.
 */
export function serialized(text: string): string | undefined {
  if (/^(?:\{"|\[\{")/u.test(text)) return 'serialized JSON'
  return /^[[{]/u.test(text) && nestedJson(text) ? 'serialized JSON' : undefined
}

/** Whether text is JSON holding a list or an object inside another, compact or holding an object; text that isn't JSON isn't. */
function nestedJson(text: string): boolean {
  try {
    const value: unknown = JSON.parse(text)
    return nested(value) && (JSON.stringify(value) === text || holdsObject(value))
  } catch {
    return false
  }
}

/** Whether a drawn value is a list or an object written out (in brackets or braces, or cut short) longer than a line takes. */
export const overlong = (text: string) => /^[[{].*[\]}…]$/su.test(text) && text.length > changeValueLength

/** Every string an item's data holds, at any depth: text the extractor wrote, which a renderer may draw as it is. */
function strings(value: unknown): string[] {
  if (typeof value === 'string') return [value]
  if (typeof value !== 'object' || value === null) return []
  return Object.values(value).flatMap(strings)
}

/** The strings the item `id` holds in either revision: its label and its data. */
function heldText(id: string, extractions: readonly Extraction[]): string[] {
  return extractions.flatMap(extraction =>
    [...extraction.entities, ...extraction.relationships].flatMap(item =>
      item.id === id ? [...(item.label === undefined ? [] : [item.label]), ...strings(item.data)] : [],
    ),
  )
}

/** Whether a drawn side is text an item holds as it is, whole or cut short at either end (`…`): the author's, not serialized. */
const verbatim = (side: string, held: readonly string[]) => {
  const core = side.replaceAll(/^…|…$/gu, '')
  return core !== '' && held.some(text => text.replaceAll(/\s+/gu, ' ').includes(core))
}

/** A value as a failure quotes it: its start, cut. */
const quoted = (text: string) => JSON.stringify(text.length > changeValueQuoted ? `${text.slice(0, changeValueQuoted)}…` : text)

export const legibleChecks: Pick<Checks, 'change-values'> = {
  async 'change-values'(driver, subject, {modes}) {
    requireDiff(subject, modes)
    await driver.load(subject, {progress: 1, comparisonMode: 'diff'})
    await driver.measure('settle')
    const drawn = await driver.measure<{ids: string[]; text: string}[]>('changeValueTexts')
    if (!drawn.length) throw new Skip('The diff draws no changed values.')
    const failures: string[] = []
    for (const {ids, text} of drawn) {
      const held = ids.flatMap(id => heldText(id, [subject.before, subject.after]))
      const problem = sides(text)
        .filter(side => !verbatim(side, held))
        .map(side => serialized(side) ?? (overlong(side) ? `a list or object over ${changeValueLength} characters` : undefined))
        .find(found => found !== undefined)
      if (problem === undefined) continue
      const where = ids.length ? ` of "${ids.join('", "')}"` : ''
      failures.push(
        `A changed value${where} is drawn as ${problem}: ${quoted(text)}. Write it as the kit's formatValue does (a short literal, or the paths that changed: changedDetails), never as JSON.`,
      )
      if (failures.length >= limit) break
    }
    return failures
  },
}
