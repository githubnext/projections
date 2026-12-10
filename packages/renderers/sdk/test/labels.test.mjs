import {test} from 'node:test'
import assert from 'node:assert/strict'

test('relationship labels use endpoint labels and a unicode arrow', async () => {
  const {entityLabels, relationshipLabel} = await import('../dist/presentation.js')
  const labels = entityLabels(
    {entities: [{id: 'api', kind: 'service', label: 'API'}]},
    {
      entities: [
        {id: 'api', kind: 'service', label: 'Old API'},
        {id: 'queue', kind: 'queue'},
      ],
    },
  )
  assert.equal(labels('api'), 'API')
  assert.equal(labels('queue'), 'queue')
  assert.equal(relationshipLabel({from: 'api', to: 'queue', kind: 'publishes'}, labels), 'API → queue (publishes)')
  assert.equal(relationshipLabel({from: 'api', to: 'queue', kind: 'Edge'}, labels), 'API → queue')
  assert.equal(relationshipLabel({from: 'x', to: 'y', kind: 'calls'}), 'x → y (calls)')
  assert.equal(relationshipLabel({from: 'api', to: 'queue', kind: 'publishes', label: 'Orders'}, labels), 'Orders')
})

test("relationship names always name the ends and kind, then the relationship's own label", async () => {
  const {entityLabels, relationshipName} = await import('../dist/presentation.js')
  const labels = entityLabels({
    entities: [
      {id: 'crate:api', kind: 'crate', label: 'api'},
      {id: 'crate:serde', kind: 'crate', label: 'serde'},
    ],
  })
  // A version range alone says nothing of what it connects.
  assert.equal(relationshipName({from: 'crate:api', to: 'crate:serde', kind: 'depends', label: '*'}, labels), 'api → serde (depends), *')
  assert.equal(relationshipName({from: 'crate:api', to: 'crate:serde', kind: 'depends'}, labels), 'api → serde (depends)')
  assert.equal(relationshipName({from: 'x', to: 'y', kind: 'edge', label: '443'}), 'x → y, 443')
})
