// The scope opening page's script (scope-opening.spec.ts bundles it): a renderer of one kit `DataTable` on the
// `ContentView` stage, as the shell draws it: opened on a changed row far down the page (`useOpeningReveal`), and
// gliding across the host's switches between Changes and All (`useScopeGlide`). The host's messages are the test's
// (`send`), and `show` mounts the page anew, a scope the host replays before the first paint included.
import {createElement as h, useMemo, useRef} from 'react'
import {flushSync} from 'react-dom'
import {createRoot, type Root} from 'react-dom/client'
import type {RendererClient} from '@githubnext/projections-renderer-sdk/client'
import type {HostMessage} from '@githubnext/projections-renderer-sdk/protocol'
import type {TableRow} from '../src/table.js'
import {DataTable, type DataTableColumn} from '../src/react/data-table.js'
import {ContentView} from '../src/react/layout-components.js'
import {useOpeningReveal} from '../src/react/shell/opening-reveal.js'
import {ScopeLandingContext, useScopeGlide} from '../src/react/shell/scope-glide.js'
import '../react.css'

interface Option {
  name: string
  type: string
  description: string
}

/**
 * How many options the table lists; the ones the comparison changes, one near the top and the last half, so All draws
 * a long run of unchanged rows the Changes scope folds; and the one the page opens on, far down the page in both.
 */
const count = 40
const changed = new Set([1, ...Array.from({length: count / 2}, (_, index) => count / 2 + index)])
const focused = 'option:30'
/** The row a wide table's page opens on: nearer its end, so the page can't scroll it a fifth of the way down. */
const focusedWide = 'option:36'

const columns: DataTableColumn<Option>[] = [
  {id: 'name', label: 'Option', value: item => item.name, font: 'code', width: 'fit'},
  {id: 'type', label: 'Type', value: item => item.type, font: 'code', width: 'fit'},
  {id: 'description', label: 'Description', value: item => item.description},
]

/**
 * A wide table instead: its options' names and types, then a column for each of many declarers, each a code value the
 * table can't wrap, so its box scrolls across as well as the page down.
 */
const declarers = 18
const wideColumns: DataTableColumn<Option>[] = [
  ...columns.slice(0, 2),
  ...Array.from({length: declarers}, (_, index): DataTableColumn<Option> => ({
    id: `declarer${index}`,
    label: `Declarer${index}`,
    value: item => `${item.type}_${index}`,
    font: 'code',
    align: 'center',
  })),
]

const option = (index: number, type: string): Option => ({
  name: `option${index}`,
  type,
  description: `What option ${index} sets, when the configuration leaves it out, and where it is allowed.`,
})

const rows: TableRow<Option>[] = Array.from({length: count}, (_, index) =>
  changed.has(index)
    ? {id: `option:${index}`, before: option(index, 'boolean'), after: option(index, 'string'), status: 'modified' as const}
    : {id: `option:${index}`, before: option(index, 'boolean'), after: option(index, 'boolean'), status: 'unchanged' as const},
)

const shown = new Set([...changed].map(index => `option:${index}`))
const scope = {changes: shown, context: new Set<string>(), shown}

declare global {
  var scopeOpening: {
    /**
     * Mounts the page anew in the scope given; the host's scope sent before the first paint, as a host replays it, if
     * `replay`; its table as wide as many declarers make it, so its box scrolls across, and opened on a row nearer its
     * end, if `wide`.
     */
    show: (scoped: boolean, replay: boolean, wide?: boolean) => void
    /** The host switches to the scope given: its filter, then the renderer drawing it. */
    switchTo: (scoped: boolean) => void
  }
}

const listeners = new Set<(message: HostMessage) => void>()
const ignore = () => undefined
/** A client that tells the shell only what the test sends, and reports nothing. */
const client: RendererClient = {
  channel: 'scope-opening',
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

const send = (message: HostMessage) => {
  for (const listener of listeners) listener(message)
}
const filter = (changesOnly: boolean): HostMessage => ({type: 'filter', query: '', changesOnly, ids: null, scope: null})

/** The shell around the table: its glide across a switch of scope, and its opening on the focused row. */
function Shell({scoped, wide}: {scoped: boolean; wide: boolean}) {
  const root = useRef<HTMLDivElement>(null)
  const environment = useMemo(() => ({reducedMotion: false}), [])
  const {reportLanding, subscribeSwitch} = useScopeGlide(root, client, scoped ? scope : undefined, environment)
  const ids = useMemo(() => new Set([wide ? focusedWide : focused]), [wide])
  useOpeningReveal(root, ids, rows, [], client, subscribeSwitch)
  return h(
    ScopeLandingContext,
    {value: reportLanding},
    h(
      'div',
      {ref: root, className: 'pk', 'data-mode': 'comparison', ...(scoped ? {'data-scope': 'changes'} : {})},
      h(ContentView, {
        children: h(DataTable<Option>, {
          label: 'Options',
          noun: 'options',
          columns: wide ? wideColumns : columns,
          rows,
          comparing: true,
          diff: true,
          progress: 1,
          emphasis: () => 1,
          selectedId: null,
          onSelect: ignore,
          ...(scoped ? {scope} : {}),
        }),
      }),
    ),
  )
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
let root: Root | undefined
let wideTable = false
globalThis.scopeOpening = {
  show(scoped, replay, wide = false) {
    root?.unmount()
    root = createRoot(container)
    wideTable = wide
    flushSync(() => root?.render(h(Shell, {scoped: false, wide})))
    // The host's scope arrives right after its documents, before anything is painted.
    if (replay) send(filter(scoped))
    if (scoped) flushSync(() => root?.render(h(Shell, {scoped, wide})))
  },
  switchTo(scoped) {
    send(filter(scoped))
    flushSync(() => root?.render(h(Shell, {scoped, wide: wideTable})))
  },
}
