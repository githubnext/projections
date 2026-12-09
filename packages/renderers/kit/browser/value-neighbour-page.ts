// The value neighbour page's script (value-neighbours.spec.ts bundles it): one inline `ValueList` of field names in
// the code font (or the font asked for), each item a selectable part (`entityId`), drawn with the items and changes asked
// for: a revision on its own, every item unchanged, or the diff of two.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ValueList, type ValueItem} from '../src/react/facts.js'
import {CardGrid, ContentView, EntityCard} from '../src/react/layout-components.js'
import '../react.css'

declare global {
  var showItems: (items: [name: string, change: ValueItem['change']][], font?: 'code' | 'text') => void
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showItems = (items, font = 'code') => {
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width: '480px'}},
        h(ContentView, {
          children: h(CardGrid, {
            label: 'Commands',
            children: h(EntityCard, {
              id: 'list',
              label: 'account show',
              kind: 'Command',
              selected: false,
              onSelect: () => undefined,
              emphasis: 0,
              children: h(ValueList, {
                label: 'JSON fields',
                font,
                items: items.map(([name, change]) => ({key: name, label: name, change, entityId: `field:${name}`})),
                emphasis: 1,
                onSelect: () => undefined,
                selectedId: null,
              }),
            }),
          }),
        }),
      ),
    )
  })
}
