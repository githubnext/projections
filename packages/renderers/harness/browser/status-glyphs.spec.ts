import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {StatusGlyph} from '@githubnext/projections-renderer-testing'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * The probe behind `status-glyphs`: a glyph drawn as a change's status is found where it is drawn, in an element of its
 * own or not, and a change icon drawn filled outside a status; a document's own text, a transition's arrow, what isn't
 * drawn, a bare mark and a status's badge are passed by.
 */
test('the status-glyphs probe finds glyphs drawn as status, and passes document text, transitions and hidden words', async ({
  page,
}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the check runs in every one.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'text-diff/cli-output-release', progress: 1, comparisonMode: 'diff'})
  await stage.measure('settle')
  expect(await stage.measure<StatusGlyph[]>('statusGlyphs')).toEqual([])
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    fixture.innerHTML = `
      <p class="found-word"><span>−</span> Removed</p>
      <p class="found-arrow"><span>→</span><span>Renamed</span></p>
      <p class="found-sign"><ins data-change="added"><span aria-hidden="true">+</span>lodash</ins></p>
      <p class="passed-transition">77 <span>→</span> <span>158 lines</span></p>
      <p class="passed-quantity"><span data-change="added">+9 lines</span></p>
      <p class="passed-code"><code>+Added</code> <span class="pk-breakable">~ Modified</span></p>
      <p class="passed-hidden"><span>−</span><span hidden>Removed</span>no value</p>
      <p class="found-filled"><ins data-change="added"><span class="pk-icon" data-icon="added" aria-hidden="true"></span>lodash</ins></p>
      <p class="passed-bare"><ins data-change="added"><span class="pk-icon" data-icon="added" data-icon-variant="bare" aria-hidden="true"></span>lodash</ins></p>
      <p class="passed-status"><span data-change-status="removed"><span class="pk-icon" data-icon="removed" aria-hidden="true"></span>Removed</span></p>`
    body.append(fixture)
  })
  const found = await stage.measure<StatusGlyph[]>('statusGlyphs')
  expect(found.map(({element, text, problem}) => [element, text, problem])).toEqual([
    ['span', '− Removed', 'before-word'],
    ['span', '→ Renamed', 'before-word'],
    ['span', '+', 'alone'],
    ['span.pk-icon', 'added', 'filled-mark'],
  ])
})
