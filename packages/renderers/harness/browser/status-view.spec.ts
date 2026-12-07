import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {EntityText} from '@githubnext/projections-renderer-testing'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * The probe behind `status-text` finds status words drawn out of view while their item is in view: a row whose status
 * cell a box scrolls past its edge, or clips. A status in view, or an item whose name is cut too (wholly out of view, or at the edge), is none of it.
 */
test('the status-text probe finds status words a box scrolls or clips out of view', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'code-statistics/long-cell', comparisonMode: 'diff'})
  await stage.measure('settle')
  // The kit's table keeps its Change column in the frame, however long a cell.
  expect((await stage.measure<EntityText[]>('statusText')).filter(text => text.outOfView)).toEqual([])
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    const row = (id: string, width: number, indent = 0) =>
      `<div data-entity-id="${id}" style="display:flex;width:${width}px;margin-left:${indent}px"><span style="flex:none;width:80px">name</span><span style="flex:none;width:${width - 160}px"></span><span class="pk-change-status" data-change-status="added">Added</span></div>`
    fixture.innerHTML = `
      <div style="width:300px;overflow-x:auto">${row('fixture-scrolled', 900)}</div>
      <div style="width:300px;overflow:hidden">${row('fixture-clipped', 900)}</div>
      <div style="width:300px;overflow-x:auto">${row('fixture-fits', 280)}</div>
      <div style="width:300px;overflow:hidden">${row('fixture-edge', 200, 285)}</div>
      <div style="width:300px;overflow:hidden"><div data-entity-id="fixture-direct" style="width:900px">direct name<span class="pk-change-status" data-change-status="added" style="margin-left:700px">Added</span></div></div>
      <div style="width:300px;overflow:hidden"><svg width="900" height="40"><g data-entity-id="fixture-svg"><title>a tooltip</title><text x="10" y="20">svg name</text><g data-change-status="added"><text x="800" y="20">Added</text></g></g></svg></div>
      <div style="width:300px;overflow:hidden"><div data-entity-id="fixture-icon" style="display:flex;width:280px"><span style="flex:none;width:80px">name</span><span class="pk-change-status" data-change-status="added" style="display:inline-block;width:24px;overflow:hidden;white-space:nowrap"><i style="display:inline-block;width:16px;height:8px;background:currentColor"></i><span style="margin-left:40px">Added</span></span></div></div>
      <div style="width:300px;overflow:hidden"><div data-entity-id="fixture-segmented" style="display:flex;width:900px"><span style="flex:none;width:600px;white-space:nowrap"><span>name</span><span style="margin-left:500px">rest</span></span><span class="pk-change-status" data-change-status="added">Added</span></div></div>
      <div style="width:300px;overflow:hidden;transform:scale(0.5);transform-origin:0 0"><div data-entity-id="fixture-scaled" style="display:flex;width:600px"><span style="flex:none;width:400px">name</span><span class="pk-change-status" data-change-status="added">Added</span></div></div>
      <style>.fixture-generated::before { content: 'Added' }</style>
      <div style="width:300px"><div data-entity-id="fixture-generated" style="width:280px">generated name <span class="pk-change-status fixture-generated" data-change-status="added" aria-label="Added"></span></div></div>`
    body.prepend(fixture)
  })
  const texts = new Map((await stage.measure<EntityText[]>('statusText')).map(text => [text.id, text]))
  expect(texts.get('fixture-scrolled')?.outOfView).toEqual(['Added'])
  expect(texts.get('fixture-clipped')?.outOfView).toEqual(['Added'])
  expect(texts.get('fixture-fits')?.outOfView).toBeUndefined()
  // An item at the edge, its name cut too (a card at a canvas's edge), is the reader's to scroll to.
  expect(texts.get('fixture-edge')?.outOfView).toBeUndefined()
  // A name of the item's own text is measured as that text; an SVG card's tooltip isn't its name.
  expect(texts.get('fixture-direct')?.outOfView).toEqual(['Added'])
  expect(texts.get('fixture-svg')?.outOfView).toEqual(['Added'])
  // An icon in view doesn't stand for words out of it.
  expect(texts.get('fixture-icon')?.outOfView).toEqual(['Added'])
  // A name cut at the edge, its last segment out of view with its status, is the reader's to scroll.
  expect(texts.get('fixture-segmented')?.outOfView ?? []).toEqual([])
  // In a box drawn at half its size, past its padding edge as drawn, the status is out of view.
  expect(texts.get('fixture-scaled')?.outOfView).toEqual(['Added'])
  // Words only generated (\`::before\`) can't be measured, so they are never called out of view.
  expect(texts.get('fixture-generated')?.outOfView ?? []).toEqual([])
})

test("the scroll probe reports each item's own scroll, an item named __proto__ included", async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'code-statistics/long-cell', comparisonMode: 'diff'})
  await stage.measure('settle')
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    // Two scrollers side by side: only the first is scrolled.
    fixture.innerHTML = `
      <div style="display:flex;gap:8px">
        <div class="fixture-first" style="height:40px;width:100px;overflow:auto"><div style="height:200px"><div data-entity-id="__proto__">first</div></div></div>
        <div style="height:40px;width:100px;overflow:auto"><div style="height:200px"><div data-entity-id="fixture-second">second</div></div></div>
      </div>`
    body.prepend(fixture)
    const first = fixture.querySelector('.fixture-first')
    if (first) first.scrollTop = 30
  })
  const offsets = new Map(await stage.measure<[string, [number, number]][]>('scroll'))
  const own = (key: string) => offsets.get(key)
  const [, page0] = own('fixture-second') ?? [0, Number.NaN]
  expect(own('__proto__')).toEqual([0, page0 + 30])
})
