// A team's own extractor, built on @githubnext/projections-prisma: its tables with a `deleted_at` column are soft-deleted, and the
// projection shows each one's convention beside the tables @githubnext/projections-prisma builds. Everything else is the
// package's default build, unchanged.
import {defaults, main, PASS_TABLES, tableId, tables, type ContractPass} from '@githubnext/projections-prisma'

const softDelete: ContractPass = {
  name: 'soft-delete',
  run(flow) {
    const {contract} = flow.analysis
    for (const [namespace, name, table] of tables(contract)) {
      if (!('deleted_at' in table.columns)) continue
      const id = `soft-delete:${name}`
      flow.graph.draw({id, kind: 'soft-delete', label: `${name} (soft-deleted)`, data: {column: 'deleted_at'}})
      flow.graph.connect({kind: 'soft-deletes', from: id, to: tableId(contract, namespace, name)})
    }
  },
}

await main(options => defaults(options).after(PASS_TABLES, softDelete))
