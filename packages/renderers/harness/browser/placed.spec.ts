import {expect, test} from '@playwright/test'
import {openStage, type EntitySample} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * The probe records where each entity sits in what scrolls around it (`placed`), so `stable-layout` tells a box that
 * highlighting scrolled into view from one that status moved: scrolling a nested container and the document changes an
 * entity's box in the viewport, never its `placed`.
 */
test('an entity keeps its placed corner however the containers around it scroll', async ({page}, testInfo) => {
  test.skip(testInfo.project.name !== 'chromium-desktop', 'The probe reads the DOM, the same in every engine.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'graph/npm-react-update', progress: 1, comparisonMode: 'diff'})
  await stage.frame.locator('.pk').evaluate(root => {
    const probe = document.createElement('div')
    probe.innerHTML = `
      <div id="probe-scroller" style="height: 120px; overflow: auto">
        <div style="position: relative; height: 4000px">
          <div data-entity-id="probe:near" style="position: absolute; top: 10px; left: 5px; width: 50px; height: 20px">near</div>
          <div data-entity-id="probe:far" style="position: absolute; top: 1800px; left: 5px; width: 50px; height: 20px">far</div>
        </div>
      </div>
      <div style="height: 3000px"></div>`
    root.append(probe)
  })
  const sample = async () =>
    new Map((await stage.measure<EntitySample[]>('samples')).filter(item => item.id.startsWith('probe:')).map(item => [item.id, item]))
  const before = await sample()
  await stage.frame.locator('#probe-scroller').evaluate(scroller => {
    scroller.scrollTop = 1795
    document.scrollingElement?.scrollBy(0, 37)
  })
  const after = await sample()
  for (const id of ['probe:near', 'probe:far']) {
    expect(after.get(id)?.box, id).not.toEqual(before.get(id)?.box)
    expect(after.get(id)?.placed, id).toEqual(before.get(id)?.placed)
  }
})
