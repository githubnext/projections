// The list gap page's script (scope-gaps.spec.ts bundles it): a list of rows, as the API view draws declarations, whose
// Changes scope folds each run of unchanged rows into a kit `Fold` row ("3 unchanged rows") and whose All scope draws
// every row, gliding between them with the page glide (`useScopeGlide`).
import {createElement as h, useRef} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {HostMessage} from '@githubnext/projections-renderer-sdk/protocol'
import {useScopeGlide} from '../src/react/shell/scope-glide.js'
import {Fold} from '../src/react/fold.js'

declare global {
  var scopeGaps: {render: (scoped: boolean) => void; send: (message: HostMessage) => void}
}

const listeners = new Set<(message: HostMessage) => void>()
const ignore = () => undefined
/** A client that tells the glide only what the test sends, and reports nothing. */
const client: RendererClient = {
  channel: 'scope-gaps',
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

/** The list's rows, in order; the changed ones are what the Changes scope shows, with a fold for each run between. */
const rows = Array.from({length: 18}, (_, index) => `row ${index}`)
const changed = new Set([0, 3, 4, 9, 10, 17])
/** Rows of two heights, as declarations whose signatures wrap. */
const heightOf = (index: number) => (index % 5 === 2 ? 52 : 30)

/** A row: its name on the left, its signature on the right. */
const Row = ({index}: {index: number}) =>
  h(
    'div',
    {
      className: 'row',
      'data-entity-id': rows[index],
      style: {height: heightOf(index), display: 'flex', gap: 24, alignItems: 'center', background: index % 2 ? '#f4f4f4' : '#fff'},
    },
    h('span', null, rows[index]),
    h('span', null, `def ${rows[index]?.replace(' ', '_')}(self) -> None`),
  )

/** What a scope draws: every row in All; in Changes, the changed rows with a fold in place of each run between. */
function entries(scoped: boolean) {
  if (!scoped) return rows.map((_, index) => h(Row, {key: rows[index], index}))
  const drawn: ReturnType<typeof h>[] = []
  let run: number[] = []
  const fold = () => {
    if (run.length) drawn.push(h(Fold, {key: `fold:${run[0]}`, count: run.length, noun: 'rows', singular: 'row', onToggle: ignore}))
    run = []
  }
  rows.forEach((_, index) => {
    if (!changed.has(index)) {
      run.push(index)
      return
    }
    fold()
    drawn.push(h(Row, {key: rows[index], index}))
  })
  fold()
  return drawn
}

/** The list, gliding between the scopes. */
function View({scoped}: {scoped: boolean}) {
  const page = useRef<HTMLDivElement>(null)
  useScopeGlide(page, client, scoped ? {} : undefined, {reducedMotion: false}, true)
  return h('div', {ref: page, className: 'page', 'data-renderer': 'gaps'}, h('div', {className: 'list'}, ...entries(scoped)))
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
flushSync(() => root.render(h(View, {scoped: true})))
globalThis.scopeGaps = {
  render: scoped => flushSync(() => root.render(h(View, {scoped}))),
  send(message) {
    for (const listener of listeners) listener(message)
  },
}
