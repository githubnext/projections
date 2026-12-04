// The data table page's script (data-table.spec.ts bundles it): a `DataTable` in a `Group` on the `ContentView` stage, as
// the kit's guide composes them, comparing packages: its first column and versions in the code font, with a renamed row,
// a changed value, an added and an unchanged row, in the mode asked for.
import {createElement as h} from 'react'
import {flushSync} from 'react-dom'
import {createRoot} from 'react-dom/client'
import type {TableRow} from '../src/table.js'
import {DataTable, type DataTableColumn} from '../src/react/data-table.js'
import {ContentView, Group} from '../src/react/layout-components.js'
import {Tag} from '../src/react/type.js'
import '../react.css'

interface Package {
  name: string
  version: string
  files: number
}

export interface TableMode {
  diff: boolean
  progress: number
  emphasis: number
}

declare global {
  var showTable: (mode: TableMode) => void
}

const columns: DataTableColumn<Package>[] = [
  {id: 'name', label: 'Package', value: item => item.name, font: 'code'},
  {id: 'version', label: 'Version', value: item => item.version, font: 'code'},
  {id: 'files', label: 'Files', value: item => item.files, sort: 'number'},
]
const rows: TableRow<Package>[] = [
  {
    id: 'engine',
    before: {name: 'Engine', version: '1.2.0', files: 12},
    after: {name: 'Engine', version: '1.3.0', files: 14},
    status: 'modified',
  },
  {
    id: 'export',
    before: {name: 'Exporter', version: '2.0.0', files: 3},
    after: {name: 'Emitter', version: '2.0.0', files: 3},
    status: 'modified',
    renamed: true,
  },
  {id: 'events', after: {name: 'Events', version: '0.1.0', files: 5}, status: 'added'},
  {
    id: 'edges',
    before: {name: 'Edges', version: '4.0.1', files: 7},
    after: {name: 'Edges', version: '4.0.1', files: 7},
    status: 'unchanged',
  },
]

const container = document.getElementById('root')
if (!container) throw new Error('The page has no #root')
const root = createRoot(container)
globalThis.showTable = ({diff, progress, emphasis}) => {
  const table = h(DataTable<Package>, {
    label: 'Packages',
    columns,
    rows,
    comparing: true,
    diff,
    progress,
    emphasis: () => emphasis,
    frozen: true,
    selectedId: null,
    onSelect: () => undefined,
  })
  flushSync(() => {
    root.render(
      h(
        'div',
        {className: 'pk'},
        h(ContentView, {
          children: [
            h(Group, {key: 'group', title: 'Packages', children: table}),
            // Tags beside it, in words and as code.
            h('p', {key: 'tags'}, h(Tag, {code: true, children: 'net/http'}), ' ', h(Tag, {children: 'Singleton'})),
          ],
        }),
      ),
    )
  })
}
