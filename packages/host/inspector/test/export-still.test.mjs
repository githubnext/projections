// A pull request artifact's still over the stage (`export/still-lifecycle.ts`): held until the renderer has drawn or
// the hold runs out, whichever comes first, then faded a frame later and removed, each once.
import {test} from 'node:test'
import {explore} from '@githubnext/projections-machine/testing'
import {stillMachine} from '../dist/ui/export/still-lifecycle.js'

const events = [{type: 'drawn'}, {type: 'held'}, {type: 'painted'}, {type: 'faded'}]

test('the still is let go once, by the drawing or the hold, and fades a frame later before it is removed', () => {
  explore(stillMachine, {
    from: {kind: 'holding'},
    events,
    transitions: {
      'the drawing or the hold lets it go, whichever comes first': ({from, event, to}) =>
        from.kind !== 'holding' || (event.type === 'drawn' || event.type === 'held') === (to.kind === 'settling'),
      'it fades only a frame after it was let go': ({from, event, effects}) =>
        !effects.some(effect => effect.type === 'fade') || (from.kind === 'settling' && event.type === 'painted'),
      'it is removed only once it has faded': ({from, event, effects}) =>
        !effects.some(effect => effect.type === 'remove') || (from.kind === 'fading' && event.type === 'faded'),
    },
    complete: true,
  })
})
