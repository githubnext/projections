import {expect, test} from '@playwright/test'
import {openStage, type RouteMeasurement} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * The `link-craft` probe (the `routes` call's `craft`) measures routes drawn as paths, lines or polylines against a
 * boundary's outline and heading: a reversal (even one shorter than the samples' spacing), a bend or a curve right behind the head, a heading crossed (a kit
 * `Group`'s title too), a run along the outline, and a boundary passed through; a route that enters square to the
 * outline, well behind its head, has nothing to report, and a marker's definition or a hidden shape is no route.
 */
test('the link-craft probe finds routes that crowd their heads or a boundary, whatever shape draws them', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'graph/service-platform', progress: 1, comparisonMode: 'diff'})
  await stage.measure('settle')
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    fixture.innerHTML = `
      <svg width="900" height="460" style="display:block">
        <g data-projections-surface="group" data-entity-id="region">
          <rect x="200" y="100" width="300" height="200" rx="10" fill="none" stroke="#888" stroke-dasharray="1.5 4"></rect>
          <text x="216" y="124">Region heading</text>
        </g>
        <polyline data-projections-route="around" data-edge-key="reversal" points="20,20 120,20 115,20" fill="none" stroke="#333"></polyline>
        <line data-projections-route="around" data-edge-key="heading" x1="240" y1="40" x2="240" y2="200" stroke="#333"></line>
        <path data-projections-route="around" data-edge-key="along" d="M 160 60 L 160 103 L 480 103 L 480 160" fill="none" stroke="#333"></path>
        <path data-projections-route="around" data-edge-key="through" d="M 150 200 L 560 200" fill="none" stroke="#333"></path>
        <path data-projections-route="around" data-edge-key="clean" d="M 400 20 L 400 220" fill="none" stroke="#333"></path>
        <g data-projections-route="around" data-edge-key="marker">
          <defs><marker id="craft-head"><path d="M 0 0 L 30 0 L 30 30 Z" stroke="#333"></path></marker></defs>
          <path d="M 20 300 L 38 300" fill="none" stroke="#333"></path>
        </g>
        <g data-projections-route="around" data-edge-key="hidden">
          <path d="M 20 330 L 60 330" fill="none" stroke="#333"></path>
          <path d="M 20 340 L 120 340 L 120 343" fill="none" stroke="#333" opacity="0"></path>
        </g>
        <path data-projections-route="around" data-edge-key="arc" d="M 20 360 C 20 379.88 36.12 396 56 396 L 62 396" fill="none" stroke="#333"></path>
        <path data-projections-route="around" data-edge-key="bend" d="M 20 440 L 520 440 L 520 446" fill="none" stroke="#333"></path>
        <path data-projections-route="around" data-edge-key="roomy" d="M -1800 250 L 209 250" fill="none" stroke="#333"></path>
        <path data-projections-route="around" data-edge-key="doubled" d="M -1980 420 L 21 420 L 20 420" fill="none" stroke="#333"></path>
        <line data-projections-route="around" data-edge-key="title" x1="650" y1="0" x2="650" y2="120" stroke="#333"></line>
      </svg>
      <section data-projections-surface="group" data-entity-id="kit-group" aria-labelledby="craft-title"
        style="position:absolute;left:600px;top:20px;width:200px;height:150px;border:1px dashed #888">
        <header data-projections-surface="band"><h3 id="craft-title" style="margin:4px;font-size:13px">Group title</h3></header>
      </section>`
    fixture.style.cssText = 'position:absolute;top:0;left:0;z-index:10;background:#fff;font:13px sans-serif'
    body.append(fixture)
  })
  const {craft = []} = await stage.measure<RouteMeasurement>('routes')
  const found = Object.fromEntries(craft.map(link => [link.id, link]))
  expect(found.reversal?.approach).toBeLessThan(8)
  // A reversal shorter than the samples' spacing on a long route still ends its straight run.
  expect(found.doubled?.approach).toBeLessThan(2)
  expect(found.heading?.headings).toEqual(['region'])
  expect(found.along?.along?.map(run => run.boundary)).toEqual(['region'])
  expect(found.through?.through).toEqual(['region'])
  expect(found.clean).toBeUndefined()
  // An arrowhead marker's definition and a hidden shape aren't the route; the drawn, straight shafts have nothing to report.
  expect(found.marker).toBeUndefined()
  expect(found.hidden).toBeUndefined()
  // A curve into a short lead-in, and a bend a few units behind the head, report the straight run as drawn.
  expect(found.arc?.approach).toBeGreaterThan(5)
  expect(found.arc?.approach).toBeLessThan(7)
  expect(found.bend?.approach).toBeGreaterThan(5)
  expect(found.bend?.approach).toBeLessThan(7)
  // Entering a boundary 9 units behind its head is room enough, measured where it crosses, not at a sample.
  expect(found.roomy).toBeUndefined()
  // A kit `Group`'s title, in its header band, is its heading.
  expect(found.title?.headings).toEqual(['kit-group'])
})
