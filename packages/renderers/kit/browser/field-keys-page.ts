// The field keys page's script (field-keys.spec.ts bundles it): entity cards in a `CardGrid` in a `Group`, each listing its raw
// data as `Fields`, as the starter renderer `projections init --renderer custom` scaffolds draws them: data keys as
// long as an API's (`client_secret_expires_at`) beside short values, and in the diff a changed value (`ValueChange`).
// The renderer checks' measures run on the page.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {clippedContent} from '../../testing/src/measure/overflow.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import {CardGrid, ContentView, EntityCard, Group} from '../src/react/layout-components.js'
import {Field, Fields} from '../src/react/fields.js'
import {ValueChange} from '../src/react/diff-components.js'
import '../react.css'

declare global {
  var showFieldKeys: (diff: boolean, width: number) => void
  var fieldKeysClipping: () => string[]
  var fieldKeysBreaks: () => ReturnType<typeof wordBreaks>
  var fieldKeysCut: () => string[]
}

const entities = [
  {
    id: 'entity:CredentialApplication',
    label: 'CredentialApplication',
    data: {client_id: 'abc123', client_secret: 'secret', client_secret_expires_at: 'always', redirect_uri: 'urn:ietf:wg:oauth:2.0:oob'},
    changed: {key: 'client_secret_expires_at', before: 'never', after: 'always'},
  },
  {
    id: 'entity:REST::V1::NotificationPolicy',
    label: 'REST::V1::NotificationPolicy',
    data: {for_not_following: 'accept', filter_private_mentions: 'always', summary: '3 notifications'},
    changed: {key: 'filter_private_mentions', before: 'filter', after: 'always'},
  },
  {
    id: 'entity:Status',
    label: 'Status',
    data: {id: '1', visibility: 'public', sensitive: 'false'},
  },
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
const select = () => undefined

globalThis.showFieldKeys = (diff, width) => {
  const cards = entities.map(entity =>
    h(EntityCard, {
      key: entity.id,
      id: entity.id,
      label: entity.label,
      titleFont: 'code',
      kind: 'Entity',
      selected: false,
      onSelect: select,
      ...(diff && entity.changed ? {change: {status: 'modified' as const}, emphasis: 1, mark: {status: 'modified' as const}} : {}),
      children: h(
        Fields,
        null,
        Object.entries(entity.data).map(([key, value]) =>
          h(Field, {
            key,
            name: key,
            children:
              diff && entity.changed?.key === key
                ? h(ValueChange, {variant: 'text', before: entity.changed.before, after: entity.changed.after})
                : value,
          }),
        ),
      ),
    }),
  )
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', ...(diff ? {'data-diff': ''} : {}), style: {width}},
        h(ContentView, {children: h(Group, {title: 'Entities', children: h(CardGrid, {label: 'Entities', children: cards})})}),
      ),
    )
  })
}

globalThis.fieldKeysClipping = () => clippedContent()
globalThis.fieldKeysBreaks = () => wordBreaks()

// Each field name cut short with an ellipsis: a word of it set whole wider than its column.
globalThis.fieldKeysCut = () =>
  [...document.querySelectorAll('.pk-field > dt .pk-unbreakable-text')].flatMap(text =>
    text.scrollWidth > text.clientWidth + 0.5 ? [`${text.closest('dt')?.textContent ?? ''} is cut short`] : [],
  )
