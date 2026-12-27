// A major release replaces the schema versions before it (decision 0093), so it can't ship while the removal ledger for
// that major (packages/schemas/removed-in-v<major>.json) still lists fields those schemas have yet to drop.
import {arrayOf, isString, parseJson, shape} from './guards.ts'
import {lineOf, type VersionProblem} from './release.ts'
import {readText} from './repo.ts'

/** The first release major that replaces schema versions: 1.0.0 replaces the v0 schemas. */
const firstReplacingMajor = 1

const isLedger = shape({removals: arrayOf(shape({schema: isString, pointer: isString, replacement: isString}))})

/** The removal ledger a release of `major` must have emptied. */
export const removalLedger = (major: number) => `packages/schemas/removed-in-v${major}.json`

/** The release major of `version` (`1` for `1.0.0-beta.1`), or undefined when it isn't one. */
function releaseMajor(version: string): number | undefined {
  const major = Number(/^(\d+)\./u.exec(version)?.[1])
  return Number.isInteger(major) ? major : undefined
}

/** Each removal still pending in the ledger for `version`'s major, as a problem at its entry; none before 1.0. */
export function pendingRemovals(root: string, version: string): VersionProblem[] {
  const major = releaseMajor(version)
  if (major === undefined || major < firstReplacingMajor) return []
  const file = removalLedger(major)
  const text = readText(root, file)
  if (text === undefined) return []
  const {removals} = parseJson(text, isLedger, file)
  return removals.map(entry => {
    const index = text.indexOf(JSON.stringify(entry.pointer))
    return {
      file,
      ...(index < 0 ? {} : {line: lineOf(text, index)}),
      message: `${version} is a major release, but ${entry.schema} still has ${entry.pointer || 'its root'} to remove (${entry.replacement}): ship that schema's next major without it and remove the entry first`,
    }
  })
}
