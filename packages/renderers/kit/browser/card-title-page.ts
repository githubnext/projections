// The card title page's script (card-titles.spec.ts bundles it): cards named by a change (`ValueChange` as an
// `EntityCard`'s label), in code and in words, stacked and inline, short enough for one line and long enough to wrap,
// each over an identifier and fields, in a card grid as a renderer's diff draws them.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ValueChange} from '../src/react/diff-components.js'
import {Field, Fields} from '../src/react/fields.js'
import {CardGrid, ContentView, EntityCard} from '../src/react/layout-components.js'
import type {TextFont} from '../src/react/type.js'
import '../react.css'

/** What a card's title holds, from top to bottom, and what follows it: each box's edges in the page. */
export interface TitleBoxes {
  id: string
  /** The title's box, as the card lays it out. */
  title: {top: number; bottom: number}
  /** Each pill the title draws. */
  pills: {top: number; bottom: number}[]
  /** Each box under the title: its identifier and its fields' names and values. */
  below: {top: number; bottom: number; text: string}[]
  /** The title's `text-box-trim`: `trim-both` for a label trimmed to its capitals. */
  trim: string
}

declare global {
  var showTitles: (width: number) => void
  var titleBoxes: () => TitleBoxes[]
}

/** A route whose method changed: on a card of the grid's width, each side wraps onto two lines. */
const route = {before: 'PUT /api/TodoItems/UpdateDetail/{id}', after: 'PATCH /api/TodoItems/UpdateDetail/{id}'}
/** A route short enough that each side stays on one line. */
const short = {before: 'PUT /items/{id}', after: 'PATCH /items/{id}'}

const noop = () => undefined

/** How a card's title holds its change: as the title itself, or inside an element of the renderer's own. */
type Holder = 'bare' | 'wrapped'

const card = (
  id: string,
  change: {before: string; after: string},
  titleFont: TextFont,
  layout: 'inline' | 'stacked',
  holder: Holder = 'bare',
) =>
  h(EntityCard, {
    key: id,
    id,
    titleFont,
    label:
      holder === 'wrapped'
        ? h('span', {title: 'Route'}, h(ValueChange, {layout, before: change.before, after: change.after}))
        : h(ValueChange, {layout, before: change.before, after: change.after}),
    identifier: 'Endpoint',
    selected: false,
    onSelect: noop,
    change: {status: 'modified'},
    mark: 'modified',
    children: h(Fields, {
      children: [
        h(Field, {key: 'authorization', name: 'authorization', children: 'required'}),
        h(Field, {key: 'handler', name: 'handler', children: 'UpdateTodoItemDetail'}),
      ],
    }),
  })

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)

globalThis.showTitles = width => {
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', style: {width}},
        h(ContentView, {
          children: h(CardGrid, {
            children: [
              card('code-inline', route, 'code', 'inline'),
              card('code-stacked', route, 'code', 'stacked'),
              card('text-inline', route, 'text', 'inline'),
              card('code-short', short, 'code', 'inline'),
              card('code-wrapped', route, 'code', 'stacked', 'wrapped'),
              // A name in code that is no change: trimmed to its capitals, as every code name is.
              h(EntityCard, {
                key: 'code-plain',
                id: 'code-plain',
                titleFont: 'code',
                label: 'GetTodoItems',
                identifier: 'Query',
                selected: false,
                onSelect: noop,
              }),
            ],
          }),
        }),
      ),
    )
  })
}

const edges = (element: Element) => {
  const box = element.getBoundingClientRect()
  return {top: box.top, bottom: box.bottom}
}

globalThis.titleBoxes = () =>
  [...document.querySelectorAll('.pk-entity-card')].map(drawn => {
    const title = drawn.querySelector('.pk-entity-card-label')
    if (!title) throw new Error('A card has no title')
    const below = [...drawn.querySelectorAll('.pk-entity-card-id, .pk-field > dt, .pk-field > dd')].map(element => ({
      ...edges(element),
      text: element.textContent,
    }))
    return {
      id: drawn.getAttribute('data-entity-id') ?? '',
      title: edges(title),
      pills: [...title.querySelectorAll('.pk-change-pill')].map(edges),
      below,
      trim: getComputedStyle(title).getPropertyValue('text-box-trim'),
    }
  })
