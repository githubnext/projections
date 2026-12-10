// The check that a header's count is what its group visibly lists (probe call `headerCounts`).
import type {ComparisonMode} from '@githubnext/projections-renderer-sdk/protocol'
import type {HeaderCount, StageSubject} from '../../types.js'
import type {CheckDriver} from '../catalog.js'
import {Skip, limit, type Checks} from '../support.js'

/** One way a host presents the subject, and how a failure names it. */
interface Presentation {
  where: string
  options: {progress: number; comparisonMode?: ComparisonMode; pane?: 'before' | 'after'}
}

/**
 * Every way the renderer presents the subject: an extraction as it is; a comparison in the diff, in each held pane and
 * at each end of the animation, as far as its modes go. The diff draws both revisions and each pane or end one, so a
 * count taken over the wrong revision shows in one of them.
 */
export function presentations(subject: StageSubject, modes: readonly ComparisonMode[]): Presentation[] {
  if (subject.mode === 'extraction') return [{where: 'In the extraction', options: {progress: 1}}]
  const shown: Presentation[] = []
  if (modes.includes('diff')) shown.push({where: 'In the diff', options: {progress: 1, comparisonMode: 'diff'}})
  const held = (['side-by-side', 'swipe'] as const).find(mode => modes.includes(mode))
  if (held) {
    shown.push(
      {where: 'In the Before pane', options: {progress: 0, comparisonMode: held, pane: 'before'}},
      {where: 'In the After pane', options: {progress: 1, comparisonMode: held, pane: 'after'}},
    )
  }
  if (modes.includes('animated')) {
    shown.push(
      {where: 'At Before (progress 0)', options: {progress: 0, comparisonMode: 'animated'}},
      {where: 'At After (progress 1)', options: {progress: 1, comparisonMode: 'animated'}},
    )
  }
  return shown
}

/** The number a count's label shows, its digits read whatever the locale groups them with; none without digits. */
export function labelNumber(label: string): number | undefined {
  const digits = /\d[\d.,\u00a0\u202f' ]*/u.exec(label)?.[0].replaceAll(/\D/gu, '')
  return digits ? Number(digits) : undefined
}

/** What is wrong with one counted element: a count that isn't what it lists, or a label that doesn't show the count. */
export function headerCountFailures(where: string, header: HeaderCount): string[] {
  const name = header.title ? `"${header.title}" (${header.element})` : header.element
  const failures: string[] = []
  if (header.count !== header.listed) {
    failures.push(
      `${where}, ${name} counts ${header.count} but visibly lists ${header.listed}: a header counts the rows its group lists, so count it from the entries they are drawn from (the kit's Group count, listedCount), not from a list of its own. Each row it lists is marked listedMark() (EntityCard and Fold mark themselves), a closed fold standing for its items.`,
    )
  }
  if (header.label !== undefined && labelNumber(header.label) !== header.count) {
    failures.push(`${where}, ${name} declares a count of ${header.count} but its label reads "${header.label}".`)
  }
  return failures
}

export const headerCountChecks: Pick<Checks, 'header-counts'> = {
  async 'header-counts'(driver: CheckDriver, subject: StageSubject, {modes}) {
    const failures: string[] = []
    let counted = 0
    for (const {where, options} of presentations(subject, modes)) {
      await driver.load(subject, options)
      await driver.measure('settle')
      const headers = await driver.measure<HeaderCount[]>('headerCounts')
      counted += headers.length
      for (const header of headers) failures.push(...headerCountFailures(where, header))
      if (failures.length >= limit) break
    }
    if (!counted && !failures.length) throw new Skip('The renderer draws no counted header (data-projections-count).')
    return failures.length > limit ? [...failures.slice(0, limit), `… and ${failures.length - limit} more.`] : failures
  },
}
