// The check that a kit card's content sits as far from its bottom edge as from its top (probe call `cardInsets`).
import type {CardInsets} from '../../types.js'
import {cardInsetSlack} from '../../constants.js'
import {limit, type Checks} from '../support.js'
import {extractionOf} from './status-room.js'

export const cardInsetChecks: Pick<Checks, 'card-insets'> = {
  async 'card-insets'(driver, subject, {phoneWidth}) {
    const found = new Map<string, {line: string; count: number}>()
    for (const width of [undefined, phoneWidth]) {
      await driver.load(extractionOf(subject), {progress: 1, ...(width !== undefined ? {width} : {})})
      await driver.measure('settle')
      const at = width === undefined ? 'At full width' : `At ${width}px`
      for (const {card, top, bottom} of await driver.measure<CardInsets[]>('cardInsets')) {
        if (Math.abs(top - bottom) <= cardInsetSlack) continue
        const key = `${width ?? 'full'} ${card.replaceAll(/\[data-entity-id="[^"]*"\]/gu, '')} ${top} ${bottom}`
        const seen = found.get(key)
        if (seen) seen.count += 1
        else {
          found.set(key, {
            count: 1,
            line: `${at}, ${card}'s content is ${top}px below its top edge but ${bottom}px above its bottom: keep the two insets equal (the kit's --pk-card-inset-block), with nothing blank at its foot.`,
          })
        }
      }
    }
    const lines = [...found.values()].map(({line, count}) => (count > 1 ? `${line} (${count} like it)` : line))
    return lines.length > limit ? [...lines.slice(0, limit), `… and ${lines.length - limit} more.`] : lines
  },
}
