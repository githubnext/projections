// The checks of a comparison's endpoints: neutral at progress 0 and 1, with no status text.
import type {EntitySample, StageSubject} from '../../types.js'
import {Skip, progressModes, limit, samples, label, type Checks} from '../support.js'
import {acrossRevisions, difference, looks} from './support.js'
import {statusWords} from './status.js'
import {scaleFailures} from './scales.js'

export const endpointChecks: Pick<Checks, 'neutral-endpoints' | 'quiet-endpoints'> = {
  async 'neutral-endpoints'(driver, subject, {modes}) {
    if (subject.mode !== 'comparison') throw new Skip('Single extractions have no endpoints.')
    if (!modes.some(mode => progressModes.includes(mode))) {
      throw new Skip('The renderer presents comparisons only in diff mode, which has no endpoints.')
    }
    const failures: string[] = []
    let compared = 0
    // Categorical colours may be ranked over both revisions; what matters is that each keeps one colour.
    const palette = new Map<string, {color: string; at: string}>()
    for (const [progress, extraction] of [
      [0, subject.before],
      [1, subject.after],
    ] as const) {
      await driver.load(subject, {progress})
      const shown = await samples(driver)
      for (const sample of shown.values()) {
        for (const [category, color] of Object.entries(sample.categories)) {
          const seen = palette.get(category)
          if (!seen) palette.set(category, {color, at: label(progress)})
          else if (seen.color !== color) {
            failures.push(
              `Category "${category}" is painted ${seen.color} at ${seen.at} but ${color} at ${label(progress)}; a category keeps one colour for the whole transition.`,
            )
          }
        }
      }
      const unchanged = await driver.compare(extraction, extraction)
      await driver.load({mode: 'comparison', before: extraction, after: extraction, comparison: unchanged}, {progress})
      const neutral = await samples(driver)
      const scaled: Parameters<typeof scaleFailures>[0][number][] = []
      for (const [key, sample] of shown) {
        const reference = neutral.get(key)
        if (!reference) continue
        compared++
        if (sample.across || reference.across) {
          scaled.push({key, shown: sample.across?.scaled ?? [], reference: reference.across?.scaled ?? []})
        }
        // Read across revisions: a shared scale (checked below) and the union's order aren't emphasis.
        const [drawn, plain] = [acrossRevisions(sample), acrossRevisions(reference)]
        if (looks(drawn) !== looks(plain)) {
          failures.push(
            `At ${label(progress)}, "${key}" is emphasized: compared with an unchanged comparison, ${difference(plain, {...drawn, box: reference.box, opacity: reference.opacity})}.`,
          )
        }
      }
      failures.push(...scaleFailures(scaled, label(progress)))
    }
    if (!compared) throw new Skip('No entity is drawn in both the comparison and an unchanged comparison, so there is nothing to compare.')
    return failures
  },

  async 'quiet-endpoints'(driver, subject, {modes}) {
    if (subject.mode !== 'comparison') throw new Skip('Single extractions have no endpoints.')
    if (!modes.some(mode => progressModes.includes(mode))) {
      throw new Skip('The renderer presents comparisons only in diff mode, which has no endpoints.')
    }
    const failures: string[] = []
    for (const progress of [0, 1]) {
      await driver.load(subject, {progress})
      for (const sample of (await samples(driver)).values()) {
        const word = shownStatus(sample, subject)
        if (word) failures.push(`At ${label(progress)}, "${sample.key}" shows "${word}"; endpoints carry no status.`)
      }
    }
    return failures.slice(0, limit)
  },
}

/**
 * The status word an entity shows, if any: one in a part that states status (`EntitySample.status`), or else one in
 * its text that its own ID, label and data don't hold, so a route `/Movies/Added` or a member `Removed` is its name.
 */
function shownStatus(sample: EntitySample, subject: Extract<StageSubject, {mode: 'comparison'}>): string | undefined {
  for (const text of sample.status ?? []) {
    const word = statusWords.exec(text)?.[0]
    if (word) return word
  }
  const named = ownText(sample.id, subject)
  for (const [word] of sample.text.matchAll(new RegExp(statusWords.source, 'gu'))) {
    if (!named.some(text => new RegExp(`\\b${word}\\b`, 'u').test(text))) return word
  }
  return undefined
}

/** Every string an item (entity or relationship) with this ID holds in either revision, with the ID itself. */
function ownText(id: string, subject: Extract<StageSubject, {mode: 'comparison'}>): string[] {
  const texts = [id]
  const collect = (value: unknown, depth: number): void => {
    if (typeof value === 'string') texts.push(value)
    else if (depth < 6 && typeof value === 'object' && value !== null) for (const item of Object.values(value)) collect(item, depth + 1)
  }
  for (const extraction of [subject.before, subject.after]) {
    for (const item of [...extraction.entities, ...extraction.relationships]) if (item.id === id) collect(item, 0)
  }
  return texts
}
