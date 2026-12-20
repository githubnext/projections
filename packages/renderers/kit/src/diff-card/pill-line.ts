// The room a diff card keeps round the lines a request method's pill leads.
import {methodLineExtra} from '../card-method.js'
import {diffCardMetrics, type DiffCardLine} from './metrics.js'

/** How much further than a diff card's line the next line stands under `lines`' last when its pill leads it. */
export function pillRoomUnder(lines: readonly DiffCardLine[]): number {
  return lines.at(-1)?.method === undefined ? 0 : methodLineExtra(diffCardMetrics.line)
}
