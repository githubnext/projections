// The scope glide page's script (scope-glide.spec.ts bundles it): a page that glides across a switch between Changes and
// All (`useScopeGlide`), with two parts that report whether they are still drawing the new scope (`useScopeLanding`)
// and a subtree that moves its own view (`ownViewChange`), its own move started as the scope changes.
import {createElement as h, useLayoutEffect, useRef} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {HostMessage} from '@githubnext/projections-renderer-sdk/protocol'
import {ownViewChange, viewChangeAnimationId} from '@githubnext/projections-renderer-sdk/presentation'
import {ScopeLandingContext, useScopeGlide, useScopeLanding} from '../src/react/shell/scope-glide.js'

/** What the test draws: the scope, the host's motion setting, and which parts are still drawing the new scope. */
interface Drawn {
  scoped: boolean
  reducedMotion: boolean
  pending: {a: boolean; b: boolean}
}

declare global {
  var scopeGlide: {render: (drawn: Drawn) => void; send: (message: HostMessage) => void; remount: (drawn: Drawn) => void}
}

const listeners = new Set<(message: HostMessage) => void>()
const ignore = () => undefined
/** A client that tells the glide only what the test sends, and reports nothing. */
const client: RendererClient = {
  channel: 'scope-glide',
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

/** A part of the picture, still drawing the new scope while `pending`. */
function Part({pending}: {pending: boolean}) {
  useScopeLanding(pending)
  return null
}

/** A drawing that moves its own view: as the scope changes, it starts its own move, as a renderer's canvas would. */
function Own({scoped}: {scoped: boolean}) {
  const moving = useRef<HTMLDivElement>(null)
  const seen = useRef(scoped)
  useLayoutEffect(() => {
    if (seen.current === scoped) return
    seen.current = scoped
    moving.current?.animate([{opacity: 0.5}, {opacity: 1}], {duration: 10_000, id: viewChangeAnimationId})
  }, [scoped])
  return h('div', {...ownViewChange, style: {height: 40}}, h('div', {ref: moving, id: 'own', style: {height: 40}}))
}

/** A block 200 px further down in All than in Changes, so a switch moves it. */
function View({scoped, reducedMotion, pending}: Drawn) {
  const page = useRef<HTMLDivElement>(null)
  const {reportLanding} = useScopeGlide(page, client, scoped ? {} : undefined, {reducedMotion})
  return h(
    ScopeLandingContext,
    {value: reportLanding},
    h(
      'div',
      {ref: page},
      h('div', {style: {height: scoped ? 0 : 200}}),
      h('div', {id: 'block', style: {height: 40, width: 100}}, 'Block'),
      // Drawn at half size by its own transform: its glide's offset is the screen's, not halved.
      h('div', {id: 'scaled', style: {height: 40, width: 100, transform: 'scale(0.5)', transformOrigin: '0 0'}}, 'Scaled'),
      h(Own, {scoped}),
      h(Part, {pending: pending.a}),
      h(Part, {pending: pending.b}),
    ),
  )
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
let root = createRoot(container)
const start: Drawn = {scoped: false, reducedMotion: false, pending: {a: false, b: false}}
flushSync(() => root.render(h(View, start)))
globalThis.scopeGlide = {
  render: drawn => flushSync(() => root.render(h(View, drawn))),
  // Mounted anew, as a renderer just opened: nothing of it painted yet.
  remount: drawn => {
    root.unmount()
    root = createRoot(container)
    flushSync(() => root.render(h(View, drawn)))
  },
  send(message) {
    for (const listener of listeners) listener(message)
  },
}
