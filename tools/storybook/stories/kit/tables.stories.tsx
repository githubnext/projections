import type {Meta, StoryObj} from '@storybook/react-vite'
import type {TableRow} from '@githubnext/projections-renderer-kit'
import {DataTable, Group, ValueList, type DataTableColumn} from '@githubnext/projections-renderer-kit/react'
import {KitPanels, type KitView} from '../../src/kit-panels.js'

/**
 * The renderer kit's `DataTable` as a renderer frame draws it, light and dark, in the diff and in each held pane of
 * side by side: a column of value lists that wraps within the width the table has to spare (`wrap`), so the columns
 * after it stay in view, and rows in groups (`group`), each group's heading once above its rows.
 */
const meta = {
  title: 'Renderer kit/Tables',
} satisfies Meta

export default meta
type Story = StoryObj<typeof meta>

const views: KitView[] = ['diff', 'before', 'after']

interface Grant {
  name: string
  clauses: string[]
  trigger: string
  lasts: string
}

const clauses = ['Installing the dependencies', 'Running the formatter', 'Opening a draft pull request', 'Replying to review threads']
const rows: TableRow<Grant>[] = [
  {
    id: 'grant:agent-merge',
    before: {name: 'Agent Merge tick', clauses: clauses.slice(0, 3), trigger: 'Scheduled tick', lasts: 'One tick'},
    after: {name: 'Agent Merge tick', clauses, trigger: 'Scheduled tick', lasts: 'One tick'},
    status: 'modified',
  },
  {
    id: 'grant:setup',
    before: {
      name: 'Repository setup',
      clauses: ['Cloning the repository', 'Installing the dependencies'],
      trigger: 'New session',
      lasts: 'Setup',
    },
    after: {
      name: 'Repository setup',
      clauses: ['Cloning the repository', 'Installing the dependencies'],
      trigger: 'New session',
      lasts: 'Setup',
    },
    status: 'unchanged',
  },
  {
    id: 'grant:canvas',
    after: {name: 'Extension canvases', clauses: ['Opening a canvas', 'Reading its state'], trigger: 'Canvas opened', lasts: 'Session'},
    status: 'added',
  },
]

const columns: DataTableColumn<Grant>[] = [
  {id: 'grant', label: 'Grant', value: grant => grant.name},
  {
    id: 'clauses',
    label: 'Clauses',
    wrap: true,
    value: grant => grant.clauses.join(', '),
    render: grant => <ValueList label={`Clauses of ${grant.name}`} items={grant.clauses.map(clause => ({key: clause, label: clause}))} />,
  },
  {id: 'trigger', label: 'Trigger', value: grant => grant.trigger},
  {id: 'lasts', label: 'Lasts', value: grant => grant.lasts},
]

const progressOf: Record<KitView, number> = {diff: 1, before: 0, after: 1}

export const WrappingColumn: Story = {
  name: 'A column that wraps',
  render: () => (
    <KitPanels
      views={views}
      render={view => (
        <Group title="Grants">
          <DataTable
            label="Grants"
            columns={columns}
            rows={view === 'diff' ? rows : rows.filter(row => (view === 'before' ? row.before : row.after) !== undefined)}
            comparing
            diff={view === 'diff'}
            progress={progressOf[view]}
            emphasis={() => 1}
          />
        </Group>
      )}
    />
  ),
}

interface Clause {
  grant: string
  text: string
  when: string
}

/** Clauses in groups by the grant they belong to: the grant's name once, as its group's heading. */
const clauseRows: TableRow<Clause>[] = [
  ...['Installing the dependencies', 'Running the formatter', 'Opening a draft pull request'].map((text, index) => ({
    id: `clause:merge/${index}`,
    before: {grant: 'Agent Merge tick', text, when: 'Covered'},
    after: {grant: 'Agent Merge tick', text, when: index === 2 ? 'Not covered' : 'Covered'},
    status: index === 2 ? ('modified' as const) : ('unchanged' as const),
  })),
  ...['Cloning the repository', 'Reading the lockfile'].map((text, index) => ({
    id: `clause:setup/${index}`,
    before: {grant: 'Repository setup', text, when: 'Covered'},
    after: {grant: 'Repository setup', text, when: 'Covered'},
    status: 'unchanged' as const,
  })),
  {id: 'clause:canvas/0', after: {grant: 'Extension canvases', text: 'Opening a canvas', when: 'Covered'}, status: 'added'},
]
const clauseColumns: DataTableColumn<Clause>[] = [
  {id: 'clause', label: 'Clause', value: clause => clause.text},
  {id: 'when', label: 'When', value: clause => clause.when},
]
const grantOf = (row: TableRow<Clause>) => {
  const grant = (row.after ?? row.before)?.grant
  return grant === undefined ? undefined : {key: grant, label: grant}
}

export const RowGroups: Story = {
  name: 'Rows in groups',
  render: () => (
    <KitPanels
      views={views}
      render={view => (
        <Group title="Clauses">
          <DataTable
            label="Clauses"
            columns={clauseColumns}
            rows={view === 'diff' ? clauseRows : clauseRows.filter(row => (view === 'before' ? row.before : row.after) !== undefined)}
            comparing
            diff={view === 'diff'}
            progress={progressOf[view]}
            emphasis={() => 1}
            group={grantOf}
            noun="clauses"
          />
        </Group>
      )}
    />
  ),
}
