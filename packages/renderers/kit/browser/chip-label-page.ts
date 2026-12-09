// The chip label page's script (chip-labels.spec.ts bundles it): chips whose labels are plain-string identifiers,
// as `ChangePills` and a code `ValueList` with `display="chips"` draw them, in a card's `Field`, at the width asked for.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {ChangePills} from '../src/react/diff-components.js'
import {ValueList} from '../src/react/facts.js'
import {Field, Fields} from '../src/react/fields.js'
import {CardGrid, ContentView, EntityCard} from '../src/react/layout-components.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import '../react.css'

declare global {
  var showChipLabels: (width: number) => void
  var textBreaks: () => ReturnType<typeof wordBreaks>
}

// Callback and method names: snake_case identifiers, one with a word too long for a narrow chip.
const names: [string, 'added' | 'removed' | 'unchanged'][] = [
  ['notify_on_held_login', 'added'],
  ['create_own_topic', 'removed'],
  ['refresh_session_token_after_password_reset', 'added'],
  ['validate', 'unchanged'],
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showChipLabels = width => {
  const items = names.map(([name, change]) => ({key: name, label: name, change}))
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width: `${width}px`}},
        h(ContentView, {
          children: h(CardGrid, {
            label: 'Models',
            children: h(EntityCard, {
              id: 'account',
              label: 'Account',
              kind: 'Model',
              selected: false,
              onSelect: () => undefined,
              emphasis: 0,
              children: h(Fields, {
                children: [
                  h(Field, {key: 'pills', name: 'callbacks', children: h(ChangePills, {label: 'Callbacks', items})}),
                  h(Field, {
                    key: 'list',
                    name: 'methods',
                    children: h(ValueList, {label: 'Methods', font: 'code', display: 'chips', items}),
                  }),
                ],
              }),
            }),
          }),
        }),
      ),
    )
  })
}

globalThis.textBreaks = () => wordBreaks()
