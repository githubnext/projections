// A check run's progress (`fixtures/check-progress.ts`), which `projections check` reads to report the checks that
// finished, and the one running, when a scenario's budget runs out.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {CheckProgressTracker} from '../dist/ui/fixtures/check-progress.js'

test('a check run records how many checks it runs, its first render, what finished and what is running', () => {
  const tracker = new CheckProgressTracker()
  assert.equal(tracker.current().done, true)
  const run = tracker.start(53)
  assert.deepEqual(tracker.current(), {
    checks: 53,
    firstRenderMs: null,
    finished: [],
    times: [],
    running: null,
    done: false,
    error: null,
  })
  run.onLoaded(1600)
  run.onStart('palette')
  const pass = {
    id: 'palette',
    title: 'Colors',
    status: 'pass',
    details: [],
    durationMs: 5,
  }
  run.onResult(pass)
  run.onStart('relationships')
  const running = tracker.current()
  assert.equal(running.firstRenderMs, 1600)
  assert.deepEqual(running.finished, [pass])
  assert.equal(running.running?.id, 'relationships')
  assert.equal(running.running?.title, 'Relationships drawn')
  assert.ok((running.running?.elapsedMs ?? -1) >= 0)
  // When each finished check started and ended, and when the running one started, from the run's start, in order.
  const [time] = running.times
  assert.equal(running.times.length, 1)
  assert.ok(time.startMs >= 0 && time.endMs >= time.startMs)
  assert.ok((running.running?.startMs ?? -1) >= time.endMs)
  run.end(new Error('The stage closed'))
  assert.deepEqual(
    {...tracker.current(), finished: [], times: []},
    {
      checks: 53,
      firstRenderMs: 1600,
      finished: [],
      times: [],
      running: null,
      done: true,
      error: 'The stage closed',
    },
  )
  // A new run forgets the last, and the old run's callbacks touch only its own progress.
  const next = tracker.start(1)
  next.onStart('palette')
  run.onStart('relationships')
  assert.equal(tracker.current().running?.id, 'palette')
  assert.equal(tracker.current().finished.length, 0)
  assert.equal(tracker.current().checks, 1)
})
