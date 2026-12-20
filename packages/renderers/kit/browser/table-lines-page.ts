// The table lines page's script (table-lines.spec.ts bundles it): five `DataTable`s whose rows and columns put every
// pair of the table's line kinds side by side or across each other, in the diff, each row's change in its heading.
// `lines`: unchanged rows only. `changes`: added, unchanged, modified around a changed cell, removed. `held`: rows
// modified around a changed cell first and last, an unchanged one between. `renamed`: the same, renamed (drawn neutral
// around their changed names). `ringed`: a selected row (the SDK's ring, whose stylesheet the spec adds) under the
// heading. Each has a tinted column and, after it, a
// column with a divider.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {TableRow} from '../src/table.js'
import {DataTable, type DataTableColumn} from '../src/react/data-table.js'
import {ContentView} from '../src/react/layout-components.js'
import '../react.css'

interface Service {
  name: string
  owner: string
  region: string
  version: string
}

declare global {
  var showLines: () => void
}

const columns: DataTableColumn<Service>[] = [
  {id: 'name', label: 'Service', value: item => item.name, font: 'code'},
  {id: 'owner', label: 'Owner', value: item => item.owner},
  {id: 'region', label: 'Region', value: item => item.region, width: 'equal', align: 'center', tint: true},
  {id: 'version', label: 'Version', value: item => item.version, font: 'code', width: 'equal', align: 'center', divider: true},
]

const service = (name: string, version = '1.0.0'): Service => ({name, owner: 'Platform', region: 'West', version})
const unchanged = (name: string): TableRow<Service> => ({id: name, before: service(name), after: service(name), status: 'unchanged'})
const modified = (name: string): TableRow<Service> => ({id: name, before: service(name), after: service(name, '1.1.0'), status: 'modified'})

const renamed = (name: string): TableRow<Service> => ({
  id: name,
  before: service(`old-${name}`),
  after: service(name),
  status: 'unchanged',
  renamed: true,
})

const tables: Record<string, TableRow<Service>[]> = {
  lines: [unchanged('alpha'), unchanged('bravo')],
  ringed: [unchanged('ringed'), unchanged('plain')],
  changes: [
    {id: 'added', after: service('added'), status: 'added'},
    unchanged('steady'),
    modified('changed'),
    {id: 'removed', before: service('removed'), status: 'removed'},
  ],
  held: [modified('first'), unchanged('middle'), modified('last')],
  renamed: [renamed('first'), unchanged('middle'), renamed('last')],
}

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showLines = () => {
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk', 'data-mode': 'comparison', style: {maxWidth: '720px'}},
        h(ContentView, {
          children: Object.entries(tables).map(([key, rows]) =>
            h(
              'div',
              {key, 'data-lines-table': key, style: {marginBottom: '24px'}},
              h(DataTable<Service>, {
                label: key,
                columns,
                rows,
                comparing: true,
                statusPlacement: 'heading',
                diff: true,
                emphasis: () => 1,
                striped: false,
                selectedId: null,
                onSelect: () => undefined,
              }),
            ),
          ),
        }),
      ),
    )
  })
  // The SDK marks the selected entity's unit; the ring stylesheet draws its ring.
  document.querySelector('[data-lines-table="ringed"] [data-entity-id="ringed"]')?.setAttribute('data-projections-ring-selected', '')
}
