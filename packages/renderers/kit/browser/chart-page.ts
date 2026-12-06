// The chart page's script (charts.spec.ts bundles it): a selectable `Group` for a chart holding a selectable `Group`
// for one of its components, whose `CardGrid` holds resource cards with long code names, a changed setting and lists, as a
// renderer of a chart's resources draws them. The SDK rings its items, and the renderer checks' measures run on it.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {connectRings} from '@githubnext/projections-renderer-sdk/rings'
import {ringFailures, ringNeutral} from '../../testing/src/measure/rings.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import {CardGrid, ContentView, EntityCard, Field, Fields, Group} from '../src/react/layout-components.js'
import {ValueList} from '../src/react/facts.js'
import {ValueChange} from '../src/react/diff-components.js'
import '../react.css'

declare global {
  var showChart: (width: number) => void
  var ring: (id: string | null, state: 'hover' | 'selected') => Promise<string[]>
  var textBreaks: () => ReturnType<typeof wordBreaks>
  var loneSeparators: () => string[]
}

const resources = [
  {id: 'resource:webhook', label: 'MutatingWebhookConfiguration', before: '.Values.admissionWebhooks.enabled', after: undefined},
  {id: 'resource:monitor', label: 'ServiceMonitor', before: '.Values.serviceMonitor.enabled', after: '.Values.serviceMonitor.targets'},
]

const jsonFields = ['closedByPullRequestsReferences', 'closedByPullRequestsReferencesTimelineItems', 'comments', 'createdAt']
const labels = ['pneumonoultramicroscopicsilicovolcanoconiosis', 'triage']

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
const rings = connectRings(globalThis.window)
const select = () => undefined

globalThis.showChart = width => {
  const card = (resource: (typeof resources)[number]) =>
    h(EntityCard, {
      key: resource.id,
      id: resource.id,
      kind: 'Resource',
      label: resource.label,
      titleFont: 'code',
      selected: false,
      onSelect: select,
      children: [
        h(Fields, {
          key: 'fields',
          children: h(Field, {
            name: 'enabled by',
            children: h(ValueChange, {variant: 'text', code: true, before: resource.before, after: resource.after}),
          }),
        }),
        // The fields a command's JSON output has, as code, and its labels, as words.
        h(ValueList, {key: 'json', label: 'JSON fields', code: true, items: jsonFields.map(name => ({key: name, label: name}))}),
        h(ValueList, {key: 'words', label: 'Labels', items: labels.map(name => ({key: name, label: name}))}),
      ],
    })
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {width}},
        h(ContentView, {
          children: h(Group, {
            id: 'chart:alerts',
            title: 'alerts',
            titleFont: 'code',
            onSelect: select,
            children: h(Group, {
              id: 'component:alerts/tests',
              title: 'tests',
              titleFont: 'code',
              level: 3,
              onSelect: select,
              children: h(CardGrid, {label: 'Resources', children: resources.map(card)}),
            }),
          }),
        }),
      ),
    )
  })
}

globalThis.ring = async (id, state) => {
  rings.set({selected: null, hovered: null})
  if (id === null) return []
  await ringNeutral(id)
  rings.set(state === 'hover' ? {hovered: id} : {selected: id})
  await new Promise<void>(resolve => {
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        resolve()
      })
    })
  })
  return ringFailures({id, state})
}

globalThis.textBreaks = () => wordBreaks()

// Each list separator drawn on a line of its own, apart from the last line of the value before it.
globalThis.loneSeparators = () =>
  [...document.querySelectorAll('.pk-value-separator')].flatMap(separator => {
    const last = [...(separator.previousElementSibling?.getClientRects() ?? [])].at(-1)
    const own = separator.getBoundingClientRect()
    return last && own.top > last.top + last.height / 2 ? [separator.parentElement?.textContent ?? ''] : []
  })
