import {expect, test} from '@playwright/test'
import {timingLine} from '../playwright/timings.js'

// The reporter's line is the key CI's shards are dealt by (tools/cli/src/lib/ci-shard.ts's testListLine): no page, so no
// browser opens for it.
test("a test's timing is keyed by its --test-list line, without an anonymous describe's empty title", () => {
  expect(timingLine(['', 'webkit-desktop', 'graph/browser/dag.spec.ts', 'cards', '', 'a title'], 'kit/browser/status.ts')).toBe(
    '[webkit-desktop] › kit/browser/status.ts › cards › a title',
  )
})

test("a test's file is named with / on Windows too", () => {
  expect(timingLine(['', 'chromium-desktop', 'x', 'a title'], 'database\\browser\\links.spec.ts')).toBe(
    '[chromium-desktop] › database/browser/links.spec.ts › a title',
  )
})
