// A pull request artifact's loading indicator (`export/loading-lifecycle.ts`): let go once the renderer has drawn, faded
// before it is removed, and turned into the page's failure only while it still shows.
import {test} from 'node:test'
import {explore} from '@githubnext/projections-machine/testing'
import {loadingMachine} from '../dist/ui/export/loading-lifecycle.js'

const events = [{type: 'drawn'}, {type: 'faded'}, {type: 'failed', message: 'unreadable'}]

test('the indicator goes once the renderer has drawn, fading first, and says a failure only while it shows', () => {
  explore(loadingMachine, {
    from: {kind: 'showing'},
    events,
    transitions: {
      'the drawing lets it go': ({from, event, to}) => from.kind !== 'showing' || event.type !== 'drawn' || to.kind === 'leaving',
      'it fades only when let go': ({from, event, effects}) =>
        !effects.some(effect => effect.type === 'fade') || (from.kind === 'showing' && event.type === 'drawn'),
      'it is removed only once it has faded': ({from, event, effects}) =>
        !effects.some(effect => effect.type === 'remove') || (from.kind === 'leaving' && event.type === 'faded'),
      'a failure shows only in place of the indicator, with its reason': ({from, event, effects}) =>
        effects.every(effect => effect.type !== 'fail' || (from.kind === 'showing' && effect.message === event.message)),
      'nothing brings it back': ({from, to}) => !['gone', 'failed'].includes(from.kind) || from.kind === to.kind,
    },
    complete: true,
  })
})
