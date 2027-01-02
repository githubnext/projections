// drizzle-schema's conformance: a convention of a team's own, composed on top of the built-in's default composition
// through its public library, as an extension of the built-in would.
import assert from 'node:assert/strict'
import {join} from 'node:path'
import {test} from 'node:test'
import {defaults, DRIZZLE, extract} from '@githubnext/projections-drizzle'
import {compose, fixtureRequest, isolated} from '@githubnext/projections-sdk/extractor/testing'
import {fixtures} from './fixtures.ts'

test('a stage of its own names the team that owns each table, on top of the built-in', async () => {
  const root = join(fixtures, 'library/postgresql/1.0')
  const result = await compose({
    builtIn: () => isolated(() => extract(fixtureRequest(root))),
    extend: () =>
      isolated(() =>
        extract(fixtureRequest(root, {inputs: {owner: 'Lending'}}), (_options, inputs) =>
          defaults().after(DRIZZLE.ENTITIES, {
            name: 'library/owners',
            run({analysis, graph}) {
              graph.draw({id: 'owner:lending', kind: 'owner', label: String(inputs.owner)})
              for (const table of analysis.tables) graph.connect({kind: 'owns', from: 'owner:lending', to: table.id})
            },
          }),
        ),
      ),
  })
  assert.ok(result.added.includes('owner:lending'))
  assert.ok(result.added.includes('owns:owner:lending->table:lending/loans'))
})
