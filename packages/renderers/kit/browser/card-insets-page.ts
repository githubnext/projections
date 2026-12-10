// The card insets page's script (card-insets.spec.ts bundles it): one kit card for each way a card can end, in a single
// extraction (`Comparing` false), so none reserves a status band, given a change or not.
import {createElement as h, type ReactNode} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {cardInsets, type CardInsets} from '@githubnext/projections-renderer-testing'
import {Chip} from '../src/react/chip.js'
import {Chips} from '../src/react/chips.js'
import {Fact, Facts, ValueList} from '../src/react/facts.js'
import {Field, Fields} from '../src/react/fields.js'
import {CardGrid, ContentView, EntityCard, RelationshipItem, RelationshipList, Stack} from '../src/react/layout-components.js'
import {Comparing} from '../src/react/shell/frame.js'
import {Text} from '../src/react/type.js'
import '../react.css'

declare global {
  var cardInsets: () => CardInsets[]
}

const noop = () => undefined
const unchanged = {status: 'unchanged' as const}
const card = (id: string, children?: ReactNode) =>
  h(EntityCard, {key: id, id, label: id, kind: 'Clause', selected: false, onSelect: noop, change: unchanged, children})
const relationship = (id: string, children: ReactNode) => h(RelationshipItem, {key: id, id, selected: false, onSelect: noop, children})

const cards = [
  card('no-body'),
  card('facts', h(Facts, {children: h(Fact, {label: 'Not covered', children: 'credentials or secret stores'})})),
  card('fields', h(Fields, {children: h(Field, {name: 'timeout', children: '30m'})})),
  card('value-list', h(ValueList, {label: 'Parameters', layout: 'stack', items: [{key: 'a', label: 'address review feedback'}]})),
  // A command's JSON fields under its summary, as code its items select (gh's --json fields, projections.trials#392).
  h(EntityCard, {
    key: 'code-values',
    id: 'code-values',
    label: 'status',
    titleFont: 'code',
    subtitle: 'Display active account and authentication state on each known GitHub host',
    selected: false,
    onSelect: noop,
    change: unchanged,
    children: h(ValueList, {
      label: 'JSON fields',
      code: true,
      onSelect: noop,
      items: [{key: 'hosts', label: 'hosts', entityId: 'field:hosts'}],
    }),
  }),
  // A code title alone, and one under a code subtitle that wraps (a plugin API's methods, projections.trials#411).
  h(EntityCard, {
    key: 'code-title',
    id: 'code-title',
    label: 'registerValueTransformer',
    titleFont: 'code',
    selected: false,
    onSelect: noop,
    change: unchanged,
  }),
  h(EntityCard, {
    key: 'code-subtitle',
    id: 'code-subtitle',
    label: 'addToSerializer',
    titleFont: 'code',
    subtitle: '(serializer, attr, block = nil, respect_plugin_enabled: true, include_condition: nil)',
    subtitleFont: 'code',
    selected: false,
    onSelect: noop,
    change: unchanged,
  }),
  card('chips', h(Chips, {label: 'Tools', children: h(Chip, {label: 'git'})})),
  card('relationships', h(RelationshipList, {label: 'Uses', children: relationship('uses:a', 'a plain relationship')})),
  card(
    'relationship-lines',
    h(RelationshipList, {
      label: 'Graders',
      children: relationship(
        'grader:a',
        h(Stack, {
          gap: 1,
          children: [
            h(Text, {key: 'name', variant: 'value', children: 'A grader'}),
            h(Text, {key: 'note', variant: 'meta', children: 'required'}),
          ],
        }),
      ),
    }),
  ),
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
flushSync(() =>
  createRoot(container).render(h(Comparing, {value: false}, h('div', {className: 'pk'}, h(ContentView, null, h(CardGrid, null, cards))))),
)
globalThis.cardInsets = cardInsets
