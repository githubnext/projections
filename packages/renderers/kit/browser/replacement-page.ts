// The replacement page's script (replacements.spec.ts bundles it): a version bump and a long identifier's rename as
// `ValueChange`s on a line (`Replacement`), in a card's fields and in a table's column that wraps, at a width given:
// wide enough for each pair on its line, or too narrow, so the new value wraps under the old one.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {TableRow} from '../src/table.js'
import {DataTable, type DataTableColumn} from '../src/react/data-table.js'
import {ValueChange} from '../src/react/diff-components.js'
import {Field, Fields} from '../src/react/fields.js'
import {CardGrid, ContentView, EntityCard, Group} from '../src/react/layout-components.js'
import {Comparing} from '../src/react/shell/frame.js'
import {ChangeArrow, Replacement, wrappedReplacementAttribute} from '../src/react/replacement.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import '../react.css'

/** How a replacement is drawn, measured on the page: where its values and its arrow's parts are. */
export interface ReplacementBoxes {
  id: string
  /** `pills` or `text`. */
  kind: string
  wrapped: boolean
  /** The arrow showing: `across` (→) or `down` (↳). */
  arrow: 'across' | 'down'
  was: Box
  now: Box
  /** The glyph's box (its ink ends at the box's right edge), and the shaft's centre line. */
  glyph: Box
  shaft: number
  /** The stem's box, where it shows. */
  stem: Box | null
  /** Where the old value's bottom edge turns straight: its left plus its radius (none for text). */
  radiusEnd: number
}

interface Box {
  left: number
  right: number
  top: number
  bottom: number
}

declare global {
  var showReplacements: (width: number) => void
  var replacementBoxes: () => ReplacementBoxes[]
  var showArrows: () => void
  var showStandalone: () => void
  var standaloneBoxes: () => {textWrapped: boolean; textArrow: boolean; pillGap: number; overflow: number; breaks: unknown[]}
  var arrowBoxes: () => ArrowBoxes[]
}

/** A `ChangeArrow` drawn on its own, beside the pill it points at, measured on the page. */
export interface ArrowBoxes {
  layout: string
  /** The shaft's centre line, and the centre of the pill after the arrow. */
  shaft: number
  pillCentre: number
  /** The stem's box and its corner's radius, where it shows; and the top of the pill after the arrow. */
  stem: Box | null
  corner: number
  pillTop: number
}

/** A version bump and a long identifier's rename, as a package's and an API's changes read. */
export const changes = {
  version: {before: '1.2.0', after: '1.3.0'},
  rename: {before: 'GetTodoItemsWithPaginationQuery', after: 'ListTodoItemsWithPaginationQuery'},
}

interface Package {
  name: string
  version: string
  handler: string
}

const columns: DataTableColumn<Package>[] = [
  {id: 'name', label: 'Package', value: item => item.name, font: 'code'},
  {id: 'version', label: 'Version', value: item => item.version, font: 'code'},
  {id: 'handler', label: 'Handler', value: item => item.handler, font: 'code', wrap: true},
]
const rows: TableRow<Package>[] = [
  {
    id: 'todo',
    before: {name: 'Todo', version: changes.version.before, handler: changes.rename.before},
    after: {name: 'Todo', version: changes.version.after, handler: changes.rename.after},
    status: 'modified',
  },
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)

globalThis.showReplacements = width => {
  const field = (id: string, change: {before: string; after: string}, variant: 'pills' | 'text' = 'pills') =>
    h(Field, {
      key: `${id}-${variant}`,
      name: id,
      font: 'code',
      children: h(ValueChange, {layout: 'inline', font: 'code', variant, ...change}),
    })
  flushSync(() => {
    root.render(
      h(
        Comparing,
        {value: true},
        h(
          'div',
          {className: 'pk', style: {width}},
          h(ContentView, {
            children: [
              h(CardGrid, {
                key: 'cards',
                children: h(EntityCard, {
                  id: 'card',
                  label: 'Todo',
                  selected: false,
                  onSelect: () => undefined,
                  change: {status: 'modified'},
                  mark: 'modified',
                  emphasis: 1,
                  children: h(Fields, {
                    children: [
                      field('version', changes.version),
                      field('handler', changes.rename),
                      field('version', changes.version, 'text'),
                      field('handler', changes.rename, 'text'),
                    ],
                  }),
                }),
              }),
              h(Group, {
                key: 'table',
                title: 'Packages',
                children: h(DataTable<Package>, {
                  label: 'Packages',
                  columns,
                  rows,
                  comparing: true,
                  diff: true,
                  progress: 1,
                  emphasis: () => 1,
                  selectedId: null,
                  onSelect: () => undefined,
                }),
              }),
            ],
          }),
        ),
      ),
    )
  })
}

const edges = (element: Element | null): Box => {
  const box = element?.getBoundingClientRect()
  return {left: box?.left ?? 0, right: box?.right ?? 0, top: box?.top ?? 0, bottom: box?.bottom ?? 0}
}

globalThis.replacementBoxes = () =>
  [...document.querySelectorAll<HTMLElement>('.pk-replacement')].map((replacement, index) => {
    const was = replacement.firstElementChild
    const stem = replacement.querySelector('.pk-change-arrow-stem')
    const down = stem !== null && getComputedStyle(stem).display !== 'none'
    const shaft = edges(replacement.querySelector('.pk-change-arrow-shaft'))
    const radius = was ? Number.parseFloat(getComputedStyle(was).borderBottomLeftRadius) || 0 : 0
    return {
      id: `${replacement.closest('[data-entity-id]')?.getAttribute('data-entity-id') ?? 'row'}-${index}`,
      kind: replacement.getAttribute('data-replacement') ?? 'pills',
      wrapped: replacement.hasAttribute(wrappedReplacementAttribute),
      arrow: down ? 'down' : 'across',
      was: edges(was),
      now: edges(replacement.querySelector('.pk-replacement-now > :last-child')),
      glyph: edges(replacement.querySelector('.pk-change-arrow-glyph')),
      shaft: (shaft.top + shaft.bottom) / 2,
      stem: down ? edges(stem) : null,
      radiusEnd: edges(was).left + radius,
    }
  })

/** A pill as `ValueChange` draws one, for a `ChangeArrow` on its own to point at. */
const pill = (text: string, change: 'removed' | 'added') =>
  h(change === 'removed' ? 'del' : 'ins', {className: 'pk-change-pill', 'data-change': change}, h('span', {className: 'pk-label'}, text))

/**
 * `ChangeArrow` on its own, as a renderer composes it, held in a box with the pill it points at: across, after an old
 * pill taller than the new one (its value on two lines), and down before a pill.
 */
globalThis.showArrows = () => {
  const row = (children: ReturnType<typeof h>[]) =>
    h('div', {style: {display: 'flex', alignItems: 'baseline', gap: 'var(--projections-space-1)'}}, ...children)
  const held = (children: ReturnType<typeof h>[]) =>
    h('span', {style: {display: 'inline-flex', alignItems: 'baseline', gap: 'var(--projections-space-1)'}}, ...children)
  const tall = h(
    'del',
    {className: 'pk-change-pill', 'data-change': 'removed', style: {width: 120}},
    h('span', {className: 'pk-label'}, changes.rename.before),
  )
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', style: {padding: 16, display: 'grid', gap: 'var(--projections-space-1)', justifyItems: 'start'}},
        row([tall, held([h(ChangeArrow, {layout: 'across'}), pill(changes.version.after, 'added')])]),
        row([h(ChangeArrow, {layout: 'down'}), pill(changes.rename.after, 'added')]),
      ),
    )
  })
}

globalThis.arrowBoxes = () =>
  [...document.querySelectorAll<HTMLElement>('.pk-change-arrow')].map(arrow => {
    const stem = arrow.querySelector('.pk-change-arrow-stem')
    const shown = stem !== null && getComputedStyle(stem).display !== 'none'
    const shaft = edges(arrow.querySelector('.pk-change-arrow-shaft'))
    const next = edges(arrow.nextElementSibling)
    return {
      layout: arrow.getAttribute('data-layout') ?? '',
      shaft: (shaft.top + shaft.bottom) / 2,
      pillCentre: (next.top + next.bottom) / 2,
      stem: shown ? edges(stem) : null,
      corner: stem ? Number.parseFloat(getComputedStyle(stem).borderBottomLeftRadius) || 0 : 0,
      pillTop: next.top,
    }
  })

/**
 * `Replacement` as a renderer composes it, with nothing of `ValueChange`'s around it: old and new as bare text in a narrow
 * box, so the new one wraps; two pills with no classes on the replacement; and a word longer than its line as text.
 */
globalThis.showStandalone = () => {
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', style: {padding: 16, display: 'grid', gap: 'var(--projections-space-3)', justifyItems: 'start'}},
        h('div', {id: 'bare', style: {width: 120}}, h(Replacement, {text: true, was: changes.rename.before, now: changes.rename.after})),
        // Bare text sides inside an identifier that wraps: each side is read apart.
        h(
          'div',
          {id: 'identified'},
          h('div', {style: {width: 56}, 'data-projections-identifier': ''}, h(Replacement, {text: true, was: 'alpha', now: 'omega'})),
        ),
        h('div', {id: 'pills'}, h(Replacement, {was: pill(changes.version.before, 'removed'), now: pill(changes.version.after, 'added')})),
        h(
          'div',
          {id: 'long', style: {width: 160}},
          h(ValueChange, {variant: 'text', font: 'code', before: 'a'.repeat(100), after: 'b'.repeat(100)}),
        ),
      ),
    )
  })
}

globalThis.standaloneBoxes = () => {
  const bare = document.querySelector('#bare .pk-replacement')
  const pills = document.querySelector('#pills .pk-replacement')
  const long = document.querySelector('#long')
  const glyph = pills?.querySelector('.pk-change-arrow')?.getBoundingClientRect()
  const old = pills?.querySelector('del')?.getBoundingClientRect()
  const marks = [...(long?.querySelectorAll('del, ins') ?? [])].map(mark => mark.getBoundingClientRect().right)
  return {
    textWrapped:
      (bare?.hasAttribute(wrappedReplacementAttribute) ?? false) && document.querySelector('#identified [data-pk-wrapped]') !== null,
    textArrow: getComputedStyle(bare?.querySelector('.pk-change-arrow-stem') ?? document.body).display !== 'none',
    pillGap: (glyph?.left ?? 0) - (old?.right ?? 0),
    overflow: Math.max(...marks) - (long?.getBoundingClientRect().right ?? 0),
    breaks: wordBreaks(document.querySelector('#identified') ?? document.body),
  }
}
