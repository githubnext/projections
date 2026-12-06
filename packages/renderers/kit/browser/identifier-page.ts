// The identifier page's script (identifiers.spec.ts bundles it): flag names drawn with the kit's `Identifier` in a
// narrow card's relationship rows, as a renderer lists a command's flags: alone on their line, beside a note, leading a
// relationship (`kind → target`), and as an item of an `Inline` or a `Stack`.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {Identifier} from '../src/react/components.js'
import {Inline, RelationshipItem, RelationshipList, Stack} from '../src/react/layout-components.js'
import {Text} from '../src/react/type.js'
import '../react.css'

declare global {
  var showIdentifiers: (names: readonly string[], width: number) => void
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
const meta = (text: string, as: 'span' | 'div' = 'span') => h(Text, {variant: 'meta', as, children: text})
const layouts = {
  alone: (name: string) => h(Identifier, {children: name}),
  noted: (name: string) => h('span', null, h(Identifier, {children: name}), ' ', meta('string')),
  // As the scaffolded renderer draws a relationship: its kind, an arrow, then where it leads.
  related: (name: string) => h('span', null, h(Identifier, {children: name}), ' → :core:notifications'),
  inline: (name: string) =>
    h(Inline, {
      gap: 1,
      children: [h(Identifier, {key: 'name', children: name}), h(Text, {key: 'note', variant: 'meta', children: 'string'})],
    }),
  stacked: (name: string) =>
    h(Stack, {
      gap: 1,
      children: [h(Identifier, {key: 'name', children: name}), h(Text, {key: 'note', variant: 'meta', as: 'div', children: 'A note'})],
    }),
}
globalThis.showIdentifiers = (names, width) =>
  flushSync(() =>
    root.render(
      h('div', {className: 'pk', style: {width}}, [
        h(RelationshipList, {
          key: 'flags',
          label: 'Flags',
          children: Object.entries(layouts).flatMap(([layout, draw]) =>
            names.map(name =>
              h(RelationshipItem, {
                key: `${layout}:${name}`,
                id: `${layout}:${name}`,
                selected: false,
                onSelect: () => undefined,
                children: draw(name),
              }),
            ),
          ),
        }),
      ]),
    ),
  )
