// The scroll anchor page's script (scroll-anchor.spec.ts bundles it): a view that keeps its opening (`useScrollAnchor`)
// with the SDK's interactions connected to a host the test plays (`globalThis.scrollAnchor.send`), re-rendered with a
// new opening when the test says (`render`), as a renderer re-renders for a selection.
import {createElement as h, useRef} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import {connectInteractions} from '@githubnext/projections-renderer-sdk/interactions'
import type {HostMessage} from '@githubnext/projections-renderer-sdk/protocol'
import {useScrollAnchor} from '../src/react/zoom.js'

declare global {
  var scrollAnchor: {render: () => void; send: (message: HostMessage) => void}
}

const listeners = new Set<(message: HostMessage) => void>()
const ignore = () => undefined
/** A client that tells the interactions only what the test sends, and reports nothing. */
const client: RendererClient = {
  channel: 'scroll-anchor',
  subscribe(listener) {
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  },
  rendered: ignore,
  select: ignore,
  annotation: ignore,
  legend: ignore,
  summary: ignore,
  scope: ignore,
  drawn: ignore,
  details: ignore,
  height: ignore,
  aspect: ignore,
  width: ignore,
  steps: ignore,
  open: ignore,
  error: ignore,
  hover: ignore,
  anchor: ignore,
  viewport: ignore,
  declareOptions: ignore,
  setControl: ignore,
  requestDocument: () => Promise.resolve(''),
  observeHeight: () => ignore,
  dispose: ignore,
}

/** A 300 px view of 1200 px of content, opening at its top, with an item at 1000–1040 px, out of view until revealed. */
function View() {
  const scroller = useRef<HTMLDivElement>(null)
  // A new opening on every render, as a renderer's can be.
  useScrollAnchor(scroller, 1, true, {x: 0, y: 0})
  return h(
    'div',
    {ref: scroller, id: 'scroller', 'data-projections-scroll': 'view', style: {height: 300, overflowY: 'auto'}},
    h(
      'div',
      {style: {position: 'relative', height: 1200}},
      h('div', {'data-entity-id': 'item', style: {position: 'absolute', top: 1000, height: 40, width: 100}}, 'Item'),
    ),
  )
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
flushSync(() => root.render(h(View)))
connectInteractions(client, container)
globalThis.scrollAnchor = {
  render: () => flushSync(() => root.render(h(View))),
  send(message) {
    for (const listener of listeners) listener(message)
  },
}
