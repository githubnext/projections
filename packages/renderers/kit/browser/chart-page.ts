// The chart page's script (charts.spec.ts bundles it): a selectable `Group` for a chart holding a selectable `Group`
// for one of its components, whose `CardGrid` holds resource cards with long code names, a changed setting and lists, as a
// renderer of a chart's resources draws them. The SDK rings its items, and the renderer checks' measures run on it.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {connectRings} from '@githubnext/projections-renderer-sdk/rings'
import {ringFailures, ringNeutral} from '../../testing/src/measure/rings.js'
import {wordBreaks} from '../../testing/src/measure/text-breaks.js'
import {clippedContent} from '../../testing/src/measure/overflow.js'
import {CardGrid, ContentView, EntityCard, Group} from '../src/react/layout-components.js'
import {Field, Fields} from '../src/react/fields.js'
import {ValueList} from '../src/react/facts.js'
import {ValueChange} from '../src/react/diff-components.js'
import {BreakableText} from '../src/react/breakable.js'
import '../react.css'

declare global {
  var showChart: (width: number) => void
  var ring: (id: string | null, state: 'hover' | 'selected') => Promise<string[]>
  var textBreaks: () => ReturnType<typeof wordBreaks>
  var clipping: () => string[]
  var loneSeparators: () => string[]
  var offSegments: () => string[]
}

const resources = [
  {id: 'resource:webhook', label: 'MutatingWebhookConfiguration', before: '.Values.admissionWebhooks.enabled', after: undefined},
  {id: 'resource:monitor', label: 'ServiceMonitor', before: '.Values.serviceMonitor.enabled', after: '.Values.serviceMonitor.targets'},
]

const jsonFields = [
  'closedByPullRequestsReferences',
  'closedByPullRequestsReferencesTimelineItems',
  'comments',
  'createdAt',
  'captain_pending_conversation?',
]
const labels = [
  'pneumonoultramicroscopicsilicovolcanoconiosis',
  'needs triage from the team that owns the alert before anyone acks it',
  'triage',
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
            // Its package as its meta, as an API renderer names a service's.
            meta: h(BreakableText, {text: 'google.golang.org/grpc/gateway/examples/internal/proto/examplepb'}),
            change: {status: 'modified'},
            emphasis: 1,
            onSelect: select,
            children: h(Group, {
              id: 'component:alerts/tests',
              title: 'tests',
              titleFont: 'code',
              // Its package as its meta, changed, as an API renderer names a service's.
              meta: h(ValueChange, {
                variant: 'text',
                layout: 'inline',
                before: 'grpc.gateway.examples.internal.proto.examplepb',
                after: 'google.golang.org/grpc/gateway/examples/internal/proto/examplepb',
              }),
              level: 3,
              onSelect: select,
              children: h(CardGrid, {
                label: 'Resources',
                children: [
                  ...resources.map(card),
                  // A removed card, its code title struck through.
                  h(EntityCard, {
                    key: 'resource:loader',
                    id: 'resource:loader',
                    kind: 'Resource',
                    label: 'Conversations::MessageSummaryLoader',
                    titleFont: 'code',
                    selected: false,
                    onSelect: select,
                    change: {status: 'removed'},
                    emphasis: 1,
                    mark: 'removed',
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
globalThis.clipping = () => clippedContent()

// Each segment set whole (`pk-unbreakable`) whose text sits off the baseline of the text before it, or that misses the
// strike or underline drawn through the text around it.
globalThis.offSegments = () =>
  [...document.querySelectorAll('.pk-unbreakable')].flatMap(segment => {
    const range = document.createRange()
    const inside = document.createTreeWalker(segment, NodeFilter.SHOW_TEXT).nextNode()
    if (!(inside instanceof Text)) return []
    range.setStart(inside, 0)
    range.setEnd(inside, 1)
    const own = range.getBoundingClientRect()
    const walker = document.createTreeWalker(segment.closest('li, .pk-entity-card-label') ?? document.body, NodeFilter.SHOW_TEXT)
    let before: Text | undefined
    for (let node = walker.nextNode(); node && node !== inside; node = walker.nextNode()) {
      if (node instanceof Text && node.data.trim() !== '' && !node.parentElement?.closest('.sr-only')) before = node
    }
    const issues: string[] = []
    if (before) {
      range.setStart(before, before.data.length - 1)
      range.setEnd(before, before.data.length)
      const previous = range.getBoundingClientRect()
      if (Math.abs(previous.top - own.top) < previous.height / 2 && Math.abs(previous.bottom - own.bottom) > 0.5) {
        issues.push(`${segment.textContent} sits ${(previous.bottom - own.bottom).toFixed(1)}px off the baseline`)
      }
    }
    const struck = (element: Element | null) => element !== null && getComputedStyle(element).textDecorationLine.includes('line-through')
    let around = false
    for (let node = segment.parentElement; node && !around; node = node.parentElement) around = struck(node)
    if (around && !struck(inside.parentElement)) issues.push(`${segment.textContent} isn't struck through with the text around it`)
    return issues
  })

// Each list separator drawn on a line of its own, apart from the last line of the value before it.
globalThis.loneSeparators = () =>
  [...document.querySelectorAll('.pk-value-separator')].flatMap(separator => {
    // The value's last drawn character, as a range measures it: a wrapped value's box spans all its lines.
    const item = separator.closest('.pk-value-item')
    const walker = item ? document.createTreeWalker(item, NodeFilter.SHOW_TEXT) : undefined
    let text: Text | undefined
    for (let node = walker?.nextNode(); node; node = walker?.nextNode()) {
      if (node instanceof Text && node.data.trim() !== '' && !separator.contains(node)) text = node
    }
    if (!text) return []
    const range = document.createRange()
    const end = text.data.trimEnd().length
    range.setStart(text, end - 1)
    range.setEnd(text, end)
    const last = range.getBoundingClientRect()
    const own = separator.getBoundingClientRect()
    return own.top > last.top + last.height / 2 ? [separator.parentElement?.textContent ?? ''] : []
  })
