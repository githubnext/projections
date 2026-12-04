// The card grid page's script (card-grid.spec.ts bundles it): a `CardGrid` of job cards in a `Group`, a workflow that
// drops 14 jobs and keeps 2, in the mode asked for.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import {CardGrid, ContentView, EntityCard, Group} from '../src/react/layout-components.js'
import '../react.css'

export interface GridMode {
  diff: boolean
  emphasis: number
}

declare global {
  var showGrid: (mode: GridMode) => void
  var selected: string[]
}

const job = (id: string) => ({id, kind: 'job', label: id})
const rows = [
  ...['build', 'test'].map(id => ({id, before: job(id), after: job(id), status: 'unchanged' as const})),
  ...Array.from({length: 14}, (_, index) => `legacy-${String(index + 1).padStart(2, '0')}`).map(id => ({
    id,
    before: job(id),
    status: 'removed' as const,
  })),
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.selected = []
globalThis.showGrid = ({diff, emphasis}) => {
  const cards = rows.map(row =>
    h(EntityCard, {
      key: row.id,
      id: row.id,
      label: row.id,
      kind: 'Job',
      selected: false,
      onSelect: (id: string) => {
        globalThis.selected.push(id)
      },
      change: row,
      emphasis,
      ...(diff && row.status !== 'unchanged' ? {mark: row} : {}),
    }),
  )
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk'},
        h(ContentView, {children: h(Group, {title: 'Jobs', children: h(CardGrid, {label: 'Jobs', children: cards})})}),
      ),
    )
  })
}
