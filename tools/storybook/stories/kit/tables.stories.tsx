import type {Meta, StoryObj} from '@storybook/react-vite'
import type {TableRow} from '@githubnext/projections-renderer-kit'
import {DataTable, Group, Stack, ValueList, type DataTableColumn} from '@githubnext/projections-renderer-kit/react'
import {KitPanels, type KitView} from '../../src/kit-panels.js'

/**
 * The renderer kit's `DataTable` as a renderer frame draws it, light and dark, in the diff and in each held pane of
 * side by side: a column of value lists that wraps within the width the table has to spare (`wrap`), so the columns
 * after it stay in view; rows in groups (`group`), each group's heading once above its rows; and each row's status as
 * an icon at the end of its heading (`statusPlacement="heading"`) in place of the Change column; and peer columns that
 * share one width (`width: 'equal'`), centered, one tinted and one after a divider; and a tinted last column set apart by
 * a divider, at the frame's right edge, which keeps that edge beside every row, in a group and bare.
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

interface Route {
  method: string
  path: string
  handler: string
  auth: string
}

/**
 * Routes, each row standing for its route and the relationship to its handler (`aliases`), so the host's selection of
 * either finds the row.
 */
const routeRows: TableRow<Route>[] = [
  {
    id: 'route:get-orders',
    aliases: ['handles:get-orders'],
    before: {method: 'GET', path: '/orders', handler: 'OrdersController#index', auth: 'Session'},
    after: {method: 'GET', path: '/orders', handler: 'OrdersController#index', auth: 'Token'},
    status: 'modified',
  },
  {
    id: 'route:get-order',
    aliases: ['handles:get-order'],
    before: {method: 'GET', path: '/orders/{id}', handler: 'OrdersController#show', auth: 'Session'},
    after: {method: 'GET', path: '/orders/{id}', handler: 'OrdersController#show', auth: 'Session'},
    status: 'unchanged',
  },
  {
    id: 'route:post-refund',
    aliases: ['handles:post-refund'],
    after: {method: 'POST', path: '/orders/{id}/refunds', handler: 'RefundsController#create', auth: 'Token'},
    status: 'added',
  },
  {
    id: 'route:delete-order',
    aliases: ['handles:delete-order'],
    before: {method: 'DELETE', path: '/orders/{id}', handler: 'OrdersController#destroy', auth: 'Session'},
    status: 'removed',
  },
]
const routeColumns: DataTableColumn<Route>[] = [
  {id: 'route', label: 'Route', value: route => `${route.method} ${route.path}`, font: 'code'},
  {id: 'handler', label: 'Handler', value: route => route.handler, font: 'code'},
  {id: 'auth', label: 'Auth', value: route => route.auth},
]

export const HeadingStatus: Story = {
  name: "Each row's status in its heading",
  render: () => (
    <KitPanels
      views={views}
      render={view => (
        <Group title="Routes">
          <DataTable
            label="Routes"
            columns={routeColumns}
            rows={view === 'diff' ? routeRows : routeRows.filter(row => (view === 'before' ? row.before : row.after) !== undefined)}
            comparing
            statusPlacement="heading"
            diff={view === 'diff'}
            progress={progressOf[view]}
            emphasis={() => 1}
            onSelect={() => undefined}
          />
        </Group>
      )}
    />
  ),
}

interface Deployment {
  service: string
  staging: string
  production: string
  canary: string
}

/** Services by environment: one column per environment, peers that share one width, centered, the canary set apart. */
const deploymentRows: TableRow<Deployment>[] = [
  {
    id: 'service:orders',
    before: {service: 'orders', staging: '2.4.0', production: '2.3.1', canary: '2.4.0'},
    after: {service: 'orders', staging: '2.5.0', production: '2.4.0', canary: '2.5.0'},
    status: 'modified',
  },
  {
    id: 'service:billing',
    before: {service: 'billing', staging: '1.9.2', production: '1.9.2', canary: '—'},
    after: {service: 'billing', staging: '1.9.2', production: '1.9.2', canary: '—'},
    status: 'unchanged',
  },
  {id: 'service:refunds', after: {service: 'refunds', staging: '0.1.0', production: '—', canary: '0.1.0'}, status: 'added'},
]
const deploymentColumns: DataTableColumn<Deployment>[] = [
  {id: 'service', label: 'Service', value: row => row.service, font: 'code'},
  {id: 'staging', label: 'Staging', value: row => row.staging, font: 'code', width: 'equal', align: 'center', divider: true},
  {id: 'production', label: 'Production', value: row => row.production, font: 'code', width: 'equal', align: 'center'},
  {id: 'canary', label: 'Canary', value: row => row.canary, font: 'code', width: 'equal', align: 'center', tint: true},
]

export const ColumnLayout: Story = {
  name: 'Columns that share a width, centered, tinted and after a divider',
  render: () => (
    <KitPanels
      views={views}
      render={view => (
        <Group title="Deployments">
          <DataTable
            label="Deployments"
            columns={deploymentColumns}
            rows={
              view === 'diff' ? deploymentRows : deploymentRows.filter(row => (view === 'before' ? row.before : row.after) !== undefined)
            }
            comparing
            statusPlacement="heading"
            changesFirst
            diff={view === 'diff'}
            progress={progressOf[view]}
            emphasis={() => 1}
            onSelect={() => undefined}
          />
        </Group>
      )}
    />
  ),
}

/** The canary set apart at the table's end: tinted and after a divider, so its cells draw the frame's right edge. */
const endColumns: DataTableColumn<Deployment>[] = [
  ...deploymentColumns.slice(0, -1).map(({divider: _divider, ...column}) => column),
  {id: 'canary', label: 'Canary', value: row => row.canary, font: 'code', width: 'equal', align: 'center', tint: true, divider: true},
]

export const TintedLastColumn: Story = {
  name: "A tinted last column at the frame's right edge, in a group and bare",
  render: () => (
    <KitPanels
      views={views}
      render={view => {
        const table = (
          <DataTable
            label="Deployments"
            columns={endColumns}
            rows={
              view === 'diff' ? deploymentRows : deploymentRows.filter(row => (view === 'before' ? row.before : row.after) !== undefined)
            }
            comparing
            statusPlacement="heading"
            changesFirst
            diff={view === 'diff'}
            progress={progressOf[view]}
            emphasis={() => 1}
            onSelect={() => undefined}
          />
        )
        return (
          <Stack gap={4}>
            <Group title="Deployments">{table}</Group>
            {table}
          </Stack>
        )
      }}
    />
  ),
}
