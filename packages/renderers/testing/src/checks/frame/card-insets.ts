// The check that a kit card's content sits as far from its bottom edge as from its top (probe call `cardInsets`).
import type {CardInsets, StageSubject} from '../../types.js'
import type {CheckDriver} from '../catalog.js'
import {cardInsetSlack} from '../../constants.js'
import {limit, type Checks} from '../support.js'
import {extractionOf} from './status-room.js'

type LoadOptions = Parameters<CheckDriver['load']>[1]

/**
 * Where the check measures a subject's cards, at full width and `phoneWidth`: its single extraction, and, for a
 * comparison, the diff, where a card's status band ends it and a view can add notes of its own (a scope's count of
 * what it leaves out) that the extraction never draws.
 */
function views(subject: StageSubject, phoneWidth: number): {where: string; subject: StageSubject; options: LoadOptions}[] {
  const sides = [
    {where: '', subject: extractionOf(subject), options: {progress: 1}},
    ...(subject.mode === 'comparison' ? [{where: ' in the diff', subject, options: {progress: 1, comparisonMode: 'diff' as const}}] : []),
  ]
  return sides.flatMap(side => [
    {...side, where: `At full width${side.where}`},
    {...side, where: `At ${phoneWidth}px${side.where}`, options: {...side.options, width: phoneWidth}},
  ])
}

export const cardInsetChecks: Pick<Checks, 'card-insets'> = {
  async 'card-insets'(driver, subject, {phoneWidth}) {
    const found = new Map<string, {line: string; count: number}>()
    for (const view of views(subject, phoneWidth)) {
      await driver.load(view.subject, view.options)
      await driver.measure('settle')
      for (const {card, top, bottom} of await driver.measure<CardInsets[]>('cardInsets')) {
        if (Math.abs(top - bottom) <= cardInsetSlack) continue
        const key = `${view.where} ${card.replaceAll(/\[data-entity-id="[^"]*"\]/gu, '')} ${top} ${bottom}`
        const seen = found.get(key)
        if (seen) seen.count += 1
        else {
          found.set(key, {
            count: 1,
            line: `${view.where}, ${card}'s content is ${top}px below its top edge but ${bottom}px above its bottom (or its status band): keep the two insets equal (the kit's --pk-card-inset-block), with nothing blank at its foot and no last line on its edge.`,
          })
        }
      }
    }
    const lines = [...found.values()].map(({line, count}) => (count > 1 ? `${line} (${count} like it)` : line))
    return lines.length > limit ? [...lines.slice(0, limit), `… and ${lines.length - limit} more.`] : lines
  },
}
