// An exported page's load hold (`export/load-hold-lifecycle.ts`): its `load` event waits until the view has drawn or
// failed, or the hold runs out, whichever comes first, and is let go once.
import {test} from 'node:test'
import {explore} from '@githubnext/projections-machine/testing'
import {loadHoldMachine} from '../dist/ui/export/load-hold-lifecycle.js'

test("the page's load is let go once, by the drawing or the hold, whichever comes first", () => {
  explore(loadHoldMachine, {
    from: {kind: 'holding'},
    events: [{type: 'settled'}, {type: 'held'}],
    transitions: {
      'the drawing or the hold lets it go': ({from, to}) => from.kind !== 'holding' || to.kind === 'released',
      'it is let go only once': ({from, effects}) => !effects.some(effect => effect.type === 'release') || from.kind === 'holding',
    },
    complete: true,
  })
})
