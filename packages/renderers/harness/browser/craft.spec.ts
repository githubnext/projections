import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {CraftReport} from '@githubnext/projections-renderer-testing'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * The craft probe behind `touching`, `repeated-headers`, `chip-density` and `mixed-treatments`: it counts boxed values
 * (not change marks), finds boxes that touch, tables whose cells repeat both headings in their visible text, and lines
 * that add a decorative color to another emphasis.
 */
test('the craft probe finds touching boxes, dense chips, repeated headings and mixed emphases, and only those', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'graph/service-platform', progress: 1, comparisonMode: 'diff'})
  await stage.measure('settle')
  const before = await stage.measure<CraftReport>('craft')
  expect(before.units.flatMap(unit => unit.touching)).toEqual([])
  expect(before.tables).toEqual([])
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    const pill = (text: string, style = '') =>
      `<span style="display:inline-block;padding:0 4px;border:1px solid #888;border-radius:3px;line-height:18px;${style}">${text}</span>`
    fixture.innerHTML = `
      <div class="touching" data-projections-unit="" style="width:400px">
        ${pill('a', 'margin-right:0')}${pill('b')}
        <span style="display:inline-block;width:8px"></span>${pill('c')}
      </div>
      <div class="dense" data-projections-unit="" style="width:400px">
        ${['one', 'two', 'three', 'four', 'five', 'six', 'seven'].map(text => pill(text, 'margin:4px')).join('')}
      </div>
      <div class="changes" data-projections-unit="" style="width:400px">
        ${['+a', '+b', '+c', '+d', '+e', '+f', '+g'].map(text => `<span data-change="added" style="display:inline-block;margin:4px;border:1px solid #888;border-radius:3px">${text}</span>`).join('')}
      </div>
      <div class="lines" data-projections-unit="" style="width:600px">
        <p class="decorated">Build on <code style="color:var(--projections-color-accent)">os</code> for label</p>
        <p class="quiet">Steps <code>checkout@v5</code> <span style="color:var(--projections-color-fg-muted)">and 8 run steps</span></p>
      </div>
      <table class="grid" data-projections-unit="">
        <thead><tr><th>os × compiler</th><th>Transparent</th><th>Background</th></tr></thead>
        <tbody>
          <tr><th>windows</th><td>windows · Transparent</td><td>windows · Background</td></tr>
          <tr><th>macos</th><td>macos · Transparent</td><td>macos · Background</td></tr>
        </tbody>
      </table>
      <table class="marks" data-projections-unit="">
        <thead><tr><th>os × compiler</th><th>Transparent</th><th>Background</th></tr></thead>
        <tbody>
          <tr><th>windows</th><td>●<span class="sr-only">windows · Transparent</span></td><td>●<span class="sr-only">windows · Background</span></td></tr>
          <tr><th>macos</th><td>●<span class="sr-only">macos · Transparent</span></td><td>●<span class="sr-only">macos · Background</span></td></tr>
        </tbody>
      </table>`
    fixture.style.cssText = 'position:absolute;top:0;left:0;z-index:10;background:#fff;font:13px sans-serif'
    body.append(fixture)
  })
  const report = await stage.measure<CraftReport>('craft')
  const unit = (name: string) => {
    const found = report.units.find(item => item.unit.includes(name))
    if (!found) throw new Error(`No unit ${name}`)
    return found
  }
  expect(unit('touching').touching).toHaveLength(1)
  expect(unit('dense').boxes).toBe(7)
  expect(unit('changes').boxes).toBe(0)
  expect(unit('lines').mixed.map(line => line.line)).toEqual(['Build on os for label'])
  expect(report.tables.map(table => table.table)).toEqual(['table.grid'])
})
