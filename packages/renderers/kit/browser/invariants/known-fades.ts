// The one list of relationships known to fade mid-move (`known-fades.json`), as the specs that scrub renderers read it.
import {readFileSync} from 'node:fs'
import type {KnownFades} from './scrub.js'

/** Where a scenario is drawn: a desktop's width or a phone's. */
export type Viewport = 'desktop' | 'phone'

/** One known fade: why, and where (both viewports unless it names them). */
interface Entry {
  reason: string
  viewports?: Viewport[]
}

const isRecord = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null && !Array.isArray(value)
const isEntry = (value: unknown): value is Entry =>
  isRecord(value) &&
  typeof value.reason === 'string' &&
  (value.viewports === undefined ||
    (Array.isArray(value.viewports) && value.viewports.every(item => item === 'desktop' || item === 'phone')))

/** `known-fades.json`'s scenarios, each edge key's entry checked as it is read. */
function read(): Map<string, Map<string, Entry>> {
  const document: unknown = JSON.parse(readFileSync(new URL('./known-fades.json', import.meta.url), 'utf8'))
  const scenarios = isRecord(document) && isRecord(document.scenarios) ? document.scenarios : {}
  return new Map(
    Object.entries(scenarios).map(([scenario, edges]) => {
      const entries = isRecord(edges) ? Object.entries(edges) : []
      return [
        scenario,
        new Map(
          entries.map(([key, entry]) => {
            if (!isEntry(entry)) {
              throw new Error(`known-fades.json: ${scenario} ${key} needs a reason (and viewports, if any, of desktop and phone)`)
            }
            return [key, entry]
          }),
        ),
      ]
    }),
  )
}

const scenarios = read()

/** The viewport a Playwright project draws at: its name ends in `mobile` for a phone. */
export const viewportOf = (project: string): Viewport => (project.endsWith('mobile') ? 'phone' : 'desktop')

/**
 * A scenario's known fades (by `<renderer package directory>/<scenario id>`) at a viewport: each edge key and its
 * reason. An entry with `viewports` applies only at those.
 */
export function knownFades(scenario: string, viewport: Viewport): KnownFades {
  return Object.fromEntries(
    [...(scenarios.get(scenario) ?? [])]
      .filter(([, entry]) => !entry.viewports || entry.viewports.includes(viewport))
      .map(([key, entry]) => [key, entry.reason]),
  )
}
