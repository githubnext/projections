import {expect, test} from '@playwright/test'
import {openStage, type RouteMeasurement, type SurfaceReport} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * The kit's primitives mark what they draw (`data-projections-surface`), and the graph canvas marks every relationship's
 * route (`data-projections-route`), so a renderer built on them is checkable without doing anything: here the graph
 * renderer, which marks nothing itself.
 */
test("the kit's graph canvas marks its routes, cards and bands, and the coverage probe finds nothing unmarked", async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the markers; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'graph/service-platform', progress: 1, comparisonMode: 'diff'})
  await stage.measure('settle')
  const marks = await stage.frame.locator('.pk').evaluate(root => ({
    links: root.querySelectorAll('.graph-link').length,
    unrouted: root.querySelectorAll('.graph-link:not([data-projections-route])').length,
    cards: root.querySelectorAll('.graph-node[data-projections-surface="card"]').length,
    bands: root.querySelectorAll('[data-projections-surface="band"] .pk-svg-status').length,
  }))
  expect(marks.links).toBeGreaterThan(0)
  expect(marks.unrouted).toBe(0)
  expect(marks.cards).toBeGreaterThan(0)
  expect(marks.bands).toBeGreaterThan(0)
  expect((await stage.measure<RouteMeasurement>('routes')).count).toBe(marks.links)
  expect(await stage.measure<SurfaceReport>('surfaces')).toEqual({unchecked: [], exempt: [], invalid: []})
})

/**
 * A renderer that draws an edge, a band and a label of its own fails the coverage check, whether the edge is straight
 * (filled by default, yet enclosing nothing) or inside a kit group, the band's text is a `pk-label`, or the label is a
 * unit painted as a pill; the kit's change regions are the kit's paint, and a list's last row is no band; declared in one place with a
 * reason, each passes as exempt with it, and a declaration without a reason is reported.
 */
test("the coverage probe finds an unmarked edge, band and label, and lists a renderer's declared exceptions with their reasons", async ({
  page,
}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {scenario: 'graph/service-platform', progress: 1, comparisonMode: 'diff'})
  await stage.measure('settle')
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    fixture.innerHTML = `
      <svg class="own-edges" width="300" height="120">
        <path class="own-edge" d="M 10 10 C 80 10 80 100 150 100" fill="none" stroke="#333" stroke-width="1.5"></path>
        <path class="kit-edge" data-projections-route="around" d="M 10 20 L 280 20" fill="none" stroke="#333"></path>
        <path class="closed" d="M 200 40 L 280 40 L 280 100 Z" fill="none" stroke="#333"></path>
        <line class="icon-stroke" x1="200" y1="110" x2="210" y2="110" stroke="#333"></line>
        <path class="straight-edge" d="M 10 60 L 150 60" stroke="#333"></path>
        <g class="keyed" data-edge-key="keyed"><path class="keyed-edge" d="M 10 80 L 200 80" fill="none" stroke="#333"></path></g>
      </svg>
      <div class="kit-group" data-projections-surface="group">
        <svg width="300" height="40"><path class="grouped-edge" d="M 10 10 C 80 10 80 30 150 30" fill="none" stroke="#333"></path></svg>
      </div>
      <div class="own-card" data-entity-id="own" style="width:240px;border:1px solid #888">
        <p style="margin:8px">Runs on ubuntu</p>
        <div class="own-band" style="background:#dafbe1;line-height:20px"><span class="pk-label">Added</span></div>
      </div>
      <div class="own-unit" data-projections-unit="" style="width:240px;padding:8px">
        <span class="own-pill" style="display:inline-block;padding:0 4px;background:#eee;line-height:18px">beta</span>
        <span class="labelled-pill" style="display:inline-block;padding:0 4px;background:#eee"><span class="pk-label">beta</span></span>
        <span class="unit-pill" data-entity-id="pill" style="display:inline-block;padding:0 4px;background:#eee;line-height:18px">gamma</span>
      </div>
      <div class="own-rows" data-entity-id="rows" style="width:240px;border:1px solid #888">
        <div class="region-row" data-change="added" style="background:#dafbe1;line-height:20px">delta</div>
        <div class="list-row" style="border-top:1px solid #888;line-height:20px"><span class="pk-label">epsilon</span></div>
        <div class="list-row" style="border-top:1px solid #888;line-height:20px"><span class="pk-label">zeta</span></div>
      </div>`
    fixture.style.cssText = 'position:absolute;top:0;left:0;z-index:10;background:#fff;font:13px sans-serif'
    body.append(fixture)
  })
  const found = await stage.measure<SurfaceReport>('surfaces')
  expect(found.unchecked.map(({kind, element}) => `${kind} ${element}`)).toEqual([
    'edge path.own-edge',
    'edge path.straight-edge',
    'edge g.keyed',
    'edge path.grouped-edge',
    'band div.own-band',
    'label span.own-pill',
    'label span.unit-pill[data-entity-id="pill"]',
  ])
  await stage.frame.locator('.pk').evaluate(root =>
    root.setAttribute(
      'data-projections-unchecked-surfaces',
      JSON.stringify({
        '.own-edge': 'A chart axis, not a relationship',
        '.keyed-edge': 'A scale tick, drawn once per key',
        '.own-card': 'A summary card the kit has no primitive for',
        '.own-pill': '',
      }),
    ),
  )
  const declared = await stage.measure<SurfaceReport>('surfaces')
  expect(declared.unchecked.map(({kind, element}) => `${kind} ${element}`)).toEqual([
    'edge path.straight-edge',
    'edge path.grouped-edge',
    'label span.own-pill',
    'label span.unit-pill[data-entity-id="pill"]',
  ])
  expect(declared.exempt.map(({element, reason}) => `${element}: ${reason}`)).toEqual([
    'path.own-edge: A chart axis, not a relationship',
    'g.keyed: A scale tick, drawn once per key',
    'div.own-band: A summary card the kit has no primitive for',
  ])
  expect(declared.invalid).toEqual(['The exception .own-pill gives no reason'])
})
