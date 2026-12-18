// The badge page's script (badges.spec.ts and badge-centring.spec.ts bundle it): icons at each size, as the kit's `Icon`
// (a CSS mask) and its `SvgIcon` (an SVG mask), at whole CSS pixels, in a variant if a cell asks for one, in the page's
// text color or a cell's own ink on its own ground.
import {createElement as h, Fragment} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {IconName, IconVariant} from '@githubnext/projections-renderer-sdk/protocol'
import {Icon, SvgIcon} from '../src/react/icons.js'

export interface BadgeCell {
  name: IconName
  kind: 'icon' | 'svg-icon'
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
                style: {position: 'absolute', left: cell.x, top: cell.y, overflow: 'visible', ...colors(cell)},
                width: cell.size,
                height: cell.size,
              },
              h(SvgIcon, {name: cell.name, ...(cell.variant ? {variant: cell.variant} : {}), x: 0, y: 0, size: cell.size}),
            ),
          ),
      ),
    ),
  )
