import {expect, test, type Page} from '@playwright/test'
import {lookChecks} from '@githubnext/projections-renderer-testing'
import {checkScenario, type CheckId, type CheckResult} from '@githubnext/projections-renderer-testing/playwright'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * A subtree marked `data-projections-off-system="<reason>"` is passed by every check of the design system's look
 * (`lookChecks`), which list it with its reason, and still held to the behavior checks. The fixture is ours: content that
 * breaks each look check and three behavior checks (`link-routes` among them: a link drawn across cards hides them
 * whatever its style), added to every renderer frame of a built-in scenario, once unmarked
 * (each check finds it) and once marked (only the behavior checks do). A new look check fails here until the fixture
 * breaks it too. Inside a card or frame that isn't marked, a marked subtree is one box: nothing in it is measured.
 */
const scenario = 'code-statistics/gateway'
const reason = 'off-system fixture'
/** Behavior checks the fixture breaks, which find it marked or not. */
const behavior = ['phone-overflow', 'wrap-before-cut', 'link-routes'] as const satisfies readonly CheckId[]

/** What breaks each check: every element's first class starts `osf-`, so its findings name it. */
const fixture = `
  <div class="osf-corner" style="position: fixed; top: 0; left: 0; width: 24px; height: 24px; background: #fbfaf8"></div>
  <p><span class="osf-palette" style="color: #d32f2f">Aa</span> <span class="osf-type" style="font: 17px Georgia, serif">Type</span></p>
  <div class="osf-spacing" style="display: inline-block; padding: 5px; border: 3px solid var(--projections-color-border); border-radius: 3px">
    <span class="osf-dot" style="display: block; width: 8px; height: 8px; background: var(--projections-color-fg)"></span>
  </div>
  <div class="osf-accent-bg" style="padding: 8px; background: var(--projections-color-added-muted)">
    <span class="osf-accent-text" style="color: var(--projections-color-removed)">Removed on added</span>
  </div>
  <div class="osf-dash" style="width: 60px; height: 20px; margin: 8px 0; border: 2px dashed var(--projections-color-fg)"></div>
  <div class="osf-frame" style="width: 120px; overflow: hidden; border: 1px solid var(--projections-color-border); border-radius: 12px">
    <div class="osf-frame-fill" style="height: 24px; background: var(--projections-color-accent-muted)"></div>
  </div>
  <div data-change="added" class="osf-region" style="width: 96px; margin: 8px 0; background: var(--projections-color-added-muted); border: 1px solid var(--projections-color-added)">
    Text that runs to several lines against its edge
  </div>
  <span class="osf-label" style="display: inline-block; padding: 1px 8px 5px; line-height: 16px; background: var(--projections-color-accent-muted)">Label</span>
  <span class="osf-holder" style="display: inline-flex; align-items: center; justify-content: center; width: 25px; height: 25px; background: var(--projections-color-accent-muted)">
    <span class="osf-mark" style="width: 8px; height: 8px; background: var(--projections-color-accent)"></span>
  </span>
  <p><span class="osf-ident" data-projections-identifier style="font-family: Georgia, serif">orderService</span></p>
  <div class="osf-unit" data-projections-unit="osf" style="width: 600px; padding: 8px">
    <p class="osf-code">See src/app/main.ts for the handler</p>
    <p><code class="osf-mixed" style="font-weight: 700; color: var(--projections-color-accent)">emphasized</code> code</p>
    <p><span class="osf-touch-a" style="border: 1px solid var(--projections-color-border); border-radius: 4px; padding: 0 4px">one</span><span class="osf-touch-b" style="border: 1px solid var(--projections-color-border); border-radius: 4px; padding: 0 4px">two</span></p>
    <p>${['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h']
      .map(
        name =>
          `<span class="osf-chip" style="margin-right: 8px; border: 1px solid var(--projections-color-border); border-radius: 4px; padding: 0 4px">${name}</span>`,
      )
      .join(' ')}</p>
    <p><span class="pk-status-text osf-status">Added</span></p>
  </div>
  <div class="pk-entity-card osf-card" style="display: flex; flex-direction: column; width: 160px; padding: 2px 8px 20px; border: 1px solid var(--projections-color-border)">
    <span>Uneven card</span>
  </div>
  <svg class="osf-svg" width="240" height="140" style="display: block">
    <g data-projections-surface="group" class="osf-boundary"><rect x="90" y="70" width="60" height="60" style="fill: none; stroke: var(--projections-color-border)" /></g>
    <path data-projections-route="crossing" data-edge-key="osf-crossing" d="M 10 20 H 230" style="fill: none; stroke: var(--projections-color-fg-muted)" />
    <path data-projections-route="" data-edge-key="osf-diagonal" d="M 10 40 L 230 60" style="fill: none; stroke: var(--projections-color-fg-muted)" />
    <path data-projections-route="" data-edge-key="osf-through" d="M 10 100 H 230" style="fill: none; stroke: var(--projections-color-fg-muted)" />
    <line class="osf-line" x1="10" y1="135" x2="230" y2="135" style="stroke: var(--projections-color-fg)" />
  </svg>
  <div class="osf-cut" style="width: 80px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis">A title that should wrap before it is cut</div>
  <div class="osf-wide" style="width: 1200px; height: 4px"></div>`

/**
 * Subtrees (`mark`, their marker or none) in what isn't marked: in a kit card and a rounded frame, content that would
 * break their insets (more room below it than above, text set against the frame's side); a hard-coded color under a
 * root that draws no box of its own (`display: contents`); a diagonal line drawn inside a link the renderer routes; and
 * words in a line of prose, between two sentences that, read without them, would join into code (`output.You`).
 */
const holdingFixture = (mark: string) => `
  <div class="pk-entity-card osf-holding-card" style="display: flex; flex-direction: column; width: 160px; padding: 8px; border: 1px solid var(--projections-color-border)">
    <div class="osf-held" ${mark} style="padding-bottom: 20px">Held content</div>
  </div>
  <div class="osf-holding-frame" style="width: 160px; margin-top: 8px; padding: 8px; border: 1px solid var(--projections-color-border); border-radius: 12px">
    <div class="osf-flush" ${mark} style="margin: 0 -8px">Text against the frame</div>
  </div>
  <div class="osf-contents" ${mark} style="display: contents"><span class="osf-holding-swatch" style="color: #d32f2f">Aa</span></div>
  <svg width="240" height="80" style="display: block">
    <g data-projections-route="" data-edge-key="osf-holding-route">
      <path ${mark} d="M 10 10 L 230 70" style="fill: none; stroke: var(--projections-color-fg-muted)" />
    </g>
  </svg>
  <div class="osf-holding-unit" data-projections-unit="osf-holding" style="width: 600px">
    <p>The output.<span ${mark}> Done. </span>You can continue.</p>
  </div>`

/** Adds `html` to every renderer frame (a frame inside the stage page), in a root marked with `marker` or not marked. */
async function addFixture(page: Page, html: string, marker?: string): Promise<void> {
  await page.addInitScript(
    ({markup, mark}) => {
      if (globalThis.self === globalThis.top) return
      const root = document.createElement('div')
      root.className = 'osf-root'
      root.style.padding = '8px'
      if (mark !== undefined) root.setAttribute('data-projections-off-system', mark)
      root.innerHTML = markup
      // Kept at the end of the body, whatever the renderer does to it.
      const keep = () => {
        // No body yet while the document starts loading.
        const body = document.querySelector('body')
        if (body && root.parentElement !== body) body.append(root)
      }
      new MutationObserver(keep).observe(document, {childList: true, subtree: true})
      document.addEventListener('DOMContentLoaded', keep)
    },
    {markup: html, mark: marker},
  )
}

/** What a result found in the fixture, without the subtrees it lists as exempt. */
const findings = (result: CheckResult | undefined) =>
  (result?.details ?? []).filter(detail => detail.includes('osf-') && !detail.startsWith('Exempt'))

const listing = `Exempt (data-projections-off-system): div.osf-root: ${reason}`

async function run(page: Page, html: string, checks: readonly CheckId[], marker?: string): Promise<Map<string, CheckResult>> {
  await addFixture(page, html, marker)
  const results = await checkScenario(page, harnessInspector(), scenario, {checks: [...checks]})
  return new Map(results.map(result => [result.id, result]))
}

test.describe('a subtree marked off the design system', () => {
  test.beforeEach(({page: _page}, info) => {
    test.skip(info.project.name.endsWith('-mobile'), 'The checks size their own frames, so desktop covers them.')
    test.slow()
  })

  test('unmarked, the fixture breaks every look check and the behavior checks', async ({page}) => {
    const results = await run(page, fixture, [...lookChecks, ...behavior])
    const missed = [...lookChecks, ...behavior].filter(id => findings(results.get(id)).length === 0)
    expect(missed, 'checks that found nothing in the unmarked fixture').toEqual([])
  })

  test('marked, the look checks pass it by and list it with its reason; the behavior checks still find it', async ({page}) => {
    const results = await run(page, fixture, [...lookChecks, ...behavior], reason)
    for (const id of lookChecks) {
      const result = results.get(id)
      expect(findings(result), id).toEqual([])
      expect(result?.details, id).toContain(listing)
    }
    for (const id of behavior) {
      const result = results.get(id)
      expect(findings(result).length, id).toBeGreaterThan(0)
      expect(result?.details, id).not.toContain(listing)
    }
  })

  const holding = (results: Map<string, CheckResult>, id: CheckId) =>
    findings(results.get(id)).filter(detail => detail.includes('osf-holding'))
  const held = ['card-insets', 'frame-edges', 'palette', 'link-shape'] as const satisfies readonly CheckId[]

  test('a card or frame that is not marked finds what it holds unmarked', async ({page}) => {
    const results = await run(page, holdingFixture(''), held)
    for (const id of held) expect(holding(results, id).length, id).toBeGreaterThan(0)
  })

  test('inside a card or frame that is not marked, a marked subtree is one box, measured only from outside', async ({page}) => {
    const results = await run(page, holdingFixture(`data-projections-off-system="${reason}"`), [...held, 'code-font'])
    for (const id of [...held, 'code-font'] as const) {
      expect.soft(holding(results, id), id).toEqual([])
      expect.soft(results.get(id)?.details, id).toContain(`Exempt (data-projections-off-system): div.osf-held: ${reason}`)
    }
    // A root that draws no box of its own is listed for what it holds.
    expect.soft(results.get('palette')?.details).toContain(`Exempt (data-projections-off-system): div.osf-contents: ${reason}`)
  })
})
