// The field page's script (fields.spec.ts bundles it): a narrow card whose `Fields` hold code `ValueList`s, inline or
// stacked, with items longer than a line and a changed item, selectable or not, as a renderer of a domain's events draws its fields and
// handlers. The renderer checks' text measures run on it.
import {Fragment, createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import {labelLines} from '../../testing/src/measure/label-lines.js'
import {CardGrid, ContentView, EntityCard, Group} from '../src/react/layout-components.js'
import {Field, Fields} from '../src/react/fields.js'
import {ValueList} from '../src/react/facts.js'
import '../react.css'

declare global {
  var showFields: (width: number, layout: 'inline' | 'stack', selectable?: boolean) => void
  var textBreaks: () => ReturnType<typeof wordBreaks>
  var nameLines: () => ReturnType<typeof labelLines>
  var offSeparators: () => string[]
  var showRich: () => void
}

const fields = {
  fields: ['Order: Order'],
  'handled by': ['OrderCancelledDomainEventHandler', 'ValidateOrAddBuyerAggregateWhenOrderStartedDomainEventHandler'],
  parameters: ['alias: string', 'paymentToken: string', 'orderId: int'],
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)

globalThis.showFields = (width, layout, selectable = false) => {
  const rows = Object.entries(fields).map(([name, items]) =>
    h(Field, {
      key: name,
      name,
      children: h(ValueList, {
        label: name,
        layout,
        font: 'code',
        // The second item added, so its separator follows its value rather than its text.
        items: items.map((item, index) => ({
          key: item,
          label: item,
          ...(index === 1 ? {change: 'added' as const} : {}),
          ...(selectable ? {entityId: `${name}:${item}`} : {}),
        })),
        ...(selectable ? {onSelect: () => undefined} : {}),
      }),
    }),
  )
  const card = h(EntityCard, {
    id: 'event:cancelled',
    label: 'OrderCancelledDomainEvent',
    titleFont: 'code',
    selected: false,
    onSelect: () => undefined,
    children: h(Fields, {children: rows}),
  })
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width}},
        h(ContentView, {children: h(Group, {title: 'Domain events', children: h(CardGrid, {children: card})})}),
      ),
    )
  })
}

globalThis.textBreaks = () => wordBreaks()
globalThis.nameLines = () => labelLines()

// Each separator after a selectable item's button that isn't on the line of the button's last character.
globalThis.offSeparators = () =>
  [...document.querySelectorAll('.pk-value-select + .pk-value-separator')].flatMap(separator => {
    const button = separator.previousElementSibling
    const walker = button ? document.createTreeWalker(button, NodeFilter.SHOW_TEXT) : undefined
    let last: Text | undefined
    for (let node = walker?.nextNode(); node; node = walker?.nextNode()) {
      if (node instanceof Text && node.data.trim() !== '' && !node.parentElement?.closest('.sr-only')) last = node
    }
    if (!last) return []
    const range = document.createRange()
    const end = last.data.trimEnd().length
    range.setStart(last, end - 1)
    range.setEnd(last, end)
    const character = range.getBoundingClientRect()
    range.selectNodeContents(separator)
    const own = range.getBoundingClientRect()
    const middle = (box: DOMRect) => box.top + box.height / 2
    return Math.abs(middle(own) - middle(character)) > character.height / 2 ? [`${button?.textContent ?? ''}${separator.textContent}`] : []
  })

// A selectable item whose label is runs of its own, a space between them.
globalThis.showRich = () => {
  const label = h(Fragment, null, h('span', {className: 'first'}, 'first'), ' ', h('span', {className: 'second'}, 'second'))
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', style: {width: 320}},
        h(ValueList, {label: 'Runs', items: [{key: 'runs', label, entityId: 'runs'}], onSelect: () => undefined}),
      ),
    )
  })
}
