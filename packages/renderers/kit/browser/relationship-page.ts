// The relationship page's script (relationships.spec.ts bundles it): a card in a `CardGrid` whose relationships are
// flags, added ones drawn on three lines (its name and type, its usage and its status; the second in a span) beside
// one-line ones.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ChangeStatus} from '../src/react/components.js'
import {CardGrid, ContentView, EntityCard, Group, RelationshipItem, RelationshipList, Stack} from '../src/react/layout-components.js'
import {Code, Text} from '../src/react/type.js'
import '../react.css'

declare global {
  var showRelationships: (emphasis: number) => void
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showRelationships = emphasis => {
  const flag = (id: string, status: 'added' | 'removed', usage: string, as: 'div' | 'span' = 'div') =>
    h(RelationshipItem, {
      key: id,
      id,
      selected: false,
      onSelect: () => undefined,
      mark: {status},
      emphasis,
      children: h(Stack, {
        gap: 1,
        as,
        children: [
          h('span', {key: 'name'}, h(Code, {children: id}), ' ', h(Text, {variant: 'meta', as: 'span', children: 'stringArray'})),
          h(Text, {key: 'usage', variant: 'meta', children: usage}),
          h(ChangeStatus, {key: 'status', change: {status}, emphasis}),
        ],
      }),
    })
  const card = h(EntityCard, {
    id: 'review',
    label: 'review',
    kind: 'Command',
    selected: false,
    onSelect: () => undefined,
    change: {status: 'modified'},
    emphasis: 0,
    children: h(RelationshipList, {
      children: [
        h(RelationshipItem, {key: 'body', id: '--body', selected: false, onSelect: () => undefined, children: '--body string'}),
        flag('--attach', 'added', 'Attach an image or video file, in <file>#<image alt text> format'),
        // The same, its lines stacked in a span.
        flag('--label', 'added', 'Add a label to the pull request when it is created', 'span'),
        h(RelationshipItem, {
          key: 'web',
          id: '--web',
          selected: false,
          onSelect: () => undefined,
          mark: {status: 'removed'},
          emphasis,
          children: '--web bool',
        }),
      ],
    }),
  })
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison'},
        h(ContentView, {children: h(Group, {title: 'gh pr', children: h(CardGrid, {label: 'Commands', children: card})})}),
      ),
    )
  })
}
