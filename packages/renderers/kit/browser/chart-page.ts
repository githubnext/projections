// The chart page's script (charts.spec.ts bundles it): a selectable `Group` for a chart holding a selectable `Group`
// for one of its components, whose `CardGrid` holds resource cards with long code names and a changed setting, as a
// renderer of a chart's resources draws them. The SDK rings its items, and the renderer checks' measures run on it.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {connectRings} from '@githubnext/projections-renderer-sdk/rings'
import {ringFailures, ringNeutral} from '../../testing/src/measure/rings.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import {CardGrid, ContentView, EntityCard, Field, Fields, Group} from '../src/react/layout-components.js'
import {ValueChange} from '../src/react/diff-components.js'
import '../react.css'

declare global {
  var showChart: (width: number) => void
  var ring: (id: string | null, state: 'hover' | 'selected') => Promise<string[]>
  var textBreaks: () => ReturnType<typeof wordBreaks>
}

const resources = [
  {id: 'resource:webhook', label: 'MutatingWebhookConfiguration', before: '.Values.admissionWebhooks.enabled', after: undefined},
  {id: 'resource:monitor', label: 'ServiceMonitor', before: '.Values.serviceMonitor.enabled', after: '.Values.serviceMonitor.targets'},
]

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
      children: h(Fields, {
        children: h(Field, {
          name: 'enabled by',
          children: h(ValueChange, {variant: 'text', code: true, before: resource.before, after: resource.after}),
        }),
      }),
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
