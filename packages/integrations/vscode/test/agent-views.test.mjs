// One view replayed through both agent adapters (`packages/cli/tests/fixtures/agent-views.json`): VS Code's
// language-model tools turn their projection tab's facts into the view the CLI's one defaults pass reads, the same pass
// the viewer's tools take (`packages/cli/src/tools/replay.rs` checks it resolves the same arguments for both), and
// read a page's report as the viewer's `current_view` does. Loaded from source with Node's type stripping.
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
import {tabView} from '../src/current-view/tab-defaults.ts'
import {pageLines} from '../src/current-view/page-text.ts'

const fixture = JSON.parse(readFileSync(new URL('../../../cli/tests/fixtures/agent-views.json', import.meta.url), 'utf8'))

test("a tab's facts are the view the CLI's defaults pass reads, as the fixture replays it", () => {
  for (const [name, view] of Object.entries(fixture.views)) assert.deepEqual(tabView(view.tab), view.view, name)
})

test("a page's report reads as the viewer's current_view reads it: modes in the toolbar's order, counts, a split", () => {
  for (const page of [fixture.page, fixture.page.split]) {
    const lines = pageLines(page.view)
    assert.deepEqual(
      lines.filter(line => page.lines.includes(line)),
      page.lines,
      lines.join('\n'),
    )
  }
})
