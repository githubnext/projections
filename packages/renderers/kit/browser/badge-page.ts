// The badge page's script (badges.spec.ts, badge-centring.spec.ts and bare-strokes.spec.ts bundle it): icons at each
// size, as the kit's `Icon` (a CSS mask), its `SvgIcon` (an SVG mask) and the SDK's `ChangeMark` (a summary bar's mark
// before a count), where a cell puts them, in a variant if a cell asks for one, in the page's text color or a cell's own
// ink on its own ground. Each cell's box is marked `data-cell`, its key.
import {createElement as h, Fragment} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {IconName, IconVariant} from '@githubnext/projections-renderer-sdk/protocol'
import {ChangeMark} from '@githubnext/projections-renderer-sdk/react'
import {Icon, SvgIcon} from '../src/react/icons.js'

export interface BadgeCell {
  name: IconName
  /** `svg-icons` cells are drawn together, in one SVG, as a graph's icons are. */
  kind: 'icon' | 'svg-icon' | 'svg-icons' | 'change-mark'
  size: number
  x: number
  y: number
  /** The variant asked for; by default the icon's own. */
  variant?: IconVariant
  /** The icon's color and the ground behind its box, by default the page's. */
  ink?: string
  ground?: string
}

declare global {
  var showBadges: (cells: BadgeCell[]) => void
}

const key = (cell: BadgeCell) => `${cell.kind}-${cell.name}-${cell.size}-${cell.variant ?? ''}-${cell.x}-${cell.y}`
const colors = (cell: BadgeCell) => ({...(cell.ink ? {color: cell.ink} : {}), ...(cell.ground ? {background: cell.ground} : {})})

const root = createRoot(document.getElementById('root')!)
globalThis.showBadges = cells =>
  flushSync(() =>
    root.render(
      h(
        Fragment,
        null,
        ...cells
          .filter(cell => cell.kind === 'icon')
          .map(cell =>
            h(
              'div',
              {
                key: key(cell),
                'data-cell': key(cell),
                style: {
                  position: 'absolute',
                  left: cell.x,
                  top: cell.y,
                  display: 'flex',
                  fontSize: cell.size,
                  lineHeight: 0,
                  ...colors(cell),
                },
              },
              h(Icon, {name: cell.name, ...(cell.variant ? {variant: cell.variant} : {})}),
            ),
          ),
        ...cells
          .filter(cell => cell.kind === 'svg-icon')
          .map(cell =>
            h(
              'svg',
              {
                key: key(cell),
                'data-cell': key(cell),
                style: {position: 'absolute', left: cell.x, top: cell.y, overflow: 'visible', ...colors(cell)},
                width: cell.size,
                height: cell.size,
              },
              h(SvgIcon, {name: cell.name, ...(cell.variant ? {variant: cell.variant} : {}), x: 0, y: 0, size: cell.size}),
            ),
          ),
        ...(cells.some(cell => cell.kind === 'svg-icons')
          ? [
              h(
                'svg',
                {key: 'svg-icons', style: {position: 'absolute', left: 0, top: 0, overflow: 'visible'}, width: 1, height: 1},
                ...cells
                  .filter(cell => cell.kind === 'svg-icons')
                  .map(cell =>
                    h(
                      'g',
                      {key: key(cell), 'data-cell': key(cell)},
                      h(SvgIcon, {
                        name: cell.name,
                        ...(cell.variant ? {variant: cell.variant} : {}),
                        x: cell.x,
                        y: cell.y,
                        size: cell.size,
                      }),
                    ),
                  ),
              ),
            ]
          : []),
        ...cells.flatMap(cell => {
          const change = cell.name
          if (cell.kind !== 'change-mark' || (change !== 'added' && change !== 'removed' && change !== 'modified')) return []
          return [
            h(
              'span',
              {key: key(cell), style: {position: 'absolute', left: cell.x, top: cell.y, fontSize: cell.size, ...colors(cell)}},
              h('span', {'data-cell': key(cell), style: {display: 'contents'}}, h(ChangeMark, {change})),
            ),
          ]
        }),
      ),
    ),
  )
