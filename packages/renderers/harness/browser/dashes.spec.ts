import {expect, test} from '@playwright/test'
import {openStage} from '@githubnext/projections-renderer-testing/playwright'
import type {DashUnderlay, UnremovedDash} from '@githubnext/projections-renderer-testing'
import {harnessInspector} from '@githubnext/projections-renderer-harness/playwright'

/**
 * Dashes mean removed: the `dashes` probe finds a dashed stroke or border on anything not marked removed, and leaves
 * dotted lines (dashes of 2px or less), removed items (`data-change="removed"`, a `removed` class) and the removed hue
 * alone.
 */
test('the dashes probe finds dashed lines and edges not marked removed, and only those', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'graph/terraform-database-replacement',
    progress: 1,
    comparisonMode: 'diff',
  })
  await stage.measure('settle')
  expect(await stage.measure<UnremovedDash[]>('dashes')).toEqual([])
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    const box = (name: string, style: string, attributes = '') =>
      `<div class="${name}" ${attributes} style="width:40px;height:20px;margin:4px;${style}"></div>`
    fixture.innerHTML = `
      ${box('dash-border', 'border:1px dashed #888')}
      ${box('dot-border', 'border:1px dotted #888')}
      ${box('dash-removed', 'border:1px dashed #888', 'data-change="removed"')}
      ${box('dash-red', 'border:1px dashed var(--projections-color-removed)')}
      <div class="removed"><div class="dash-in-removed" style="width:40px;height:20px;border:1px dashed #888"></div></div>
      <svg width="200" height="40">
        <line class="dash-line" x1="0" y1="10" x2="200" y2="10" stroke="#888" stroke-dasharray="4 4" />
        <line class="dot-line" x1="0" y1="20" x2="200" y2="20" stroke="#888" stroke-dasharray="1.5 3" />
        <line class="dash-odd" x1="0" y1="30" x2="200" y2="30" stroke="#888" stroke-dasharray="1 2 5" />
      </svg>
      <svg width="200" height="200" viewBox="0 0 200 200">
        <line class="dash-percent" x1="0" y1="10" x2="200" y2="10" stroke="#888" stroke-dasharray="2% 2%" />
        <g class="focused-unit" data-projections-unit="" tabindex="0">
          <rect data-projections-edge="" x="10" y="100" width="100" height="50" fill="none" stroke="#888" stroke-dasharray="12 4" />
        </g>
      </svg>
      <svg width="200" height="40" viewBox="0 0 100 20">
        <line class="dot-scaled-up" x1="0" y1="10" x2="100" y2="10" stroke="#888" stroke-dasharray="1.5 3" />
        <line class="dot-non-scaling" x1="0" y1="15" x2="100" y2="15" stroke="#888" stroke-dasharray="1.5 3" vector-effect="non-scaling-stroke" />
      </svg>
      <svg width="100" height="100" style="transform: scale(2); transform-origin: 0 0">
        <line class="dot-percent-transformed" x1="0" y1="10" x2="100" y2="10" stroke="#888" stroke-dasharray="1% 1%" />
      </svg>
      <svg width="200" height="40">
        <line class="dot-stretched" x1="0" y1="10" x2="50" y2="10" stroke="#888" stroke-dasharray="1.5 3" transform="scale(4 0.25)" />
        <path class="dot-calibrated" d="M0 30 H200" stroke="#888" stroke-dasharray="1.5 3" pathLength="20" />
      </svg>
      <svg width="100" height="100" viewBox="0 0 1000 1000">
        <line class="dash-scaled-down" x1="0" y1="10" x2="1000" y2="10" stroke="#888" stroke-width="10" stroke-dasharray="15 15" />
      </svg>
      <style>.pseudo-hidden::after { content: ''; display: block; height: 4px; border: 1px dashed #888; visibility: hidden }</style>
      <div class="pseudo-hidden"></div>
      <style>.pseudo-shown::after { content: ''; position: absolute; width: 40px; height: 4px; border: 1px dashed #888 }</style>
      <div class="pseudo-shown"></div>`
    fixture.style.cssText = 'position:absolute;top:0;left:0;z-index:10;background:#fff'
    body.append(fixture)
    // A unit with keyboard focus, its edge drawn dashed as the SDK's focus ring draws it.
    // `focusVisible` isn't in every TypeScript DOM library yet.
    const visibly: FocusOptions & {focusVisible: boolean} = {focusVisible: true}
    fixture.querySelector<SVGGElement>('.focused-unit')?.focus(visibly)
  })
  const found = (await stage.measure<UnremovedDash[]>('dashes')).map(dash => `${dash.element} ${dash.property}`)
  expect(found.toSorted()).toEqual(
    [
      ...['top', 'right', 'bottom', 'left'].map(side => `div.dash-border border-${side}`),
      ...['top', 'right', 'bottom', 'left'].map(side => `div.pseudo-shown::after border-${side}`),
      'line.dash-line stroke',
      'line.dash-odd stroke',
      'line.dash-percent stroke',
      'line.dot-scaled-up stroke',
      'line.dot-stretched stroke',
      'path.dot-calibrated stroke',
    ].toSorted(),
  )
})

/**
 * A dashed edge is drawn alone: the `dashUnderlays` probe finds a stroke painted under a dashed one along the same
 * outline, which shows in its gaps: even dashed alike on a different outline, shorter than the dashed one, or with
 * caps reaching into its gaps. It leaves alone a crossfade, one outline dashed twice alike (however the pattern is
 * written), a stroke a dashed one only crosses or covers with its fill, focus rings, and strokes elsewhere (however long
 * a calibrated line's dashes are, its stroke is as wide as it is drawn).
 */
test('a removed card shows its own surface between its dashes, and the probe finds a stroke that shows there', async ({page}, info) => {
  test.skip(info.project.name !== 'chromium-desktop', 'One engine shows the probe works; the checks run in every one.')
  const stage = await openStage(page, harnessInspector(), {
    scenario: 'graph/terraform-database-replacement',
    progress: 1,
    comparisonMode: 'diff',
  })
  await stage.measure('settle')
  await expect(stage.frame.locator('.graph-node[data-change="removed"]:not(.pk-compact) > .node-surface').first()).toBeAttached()
  expect(await stage.measure<DashUnderlay[]>('dashUnderlays')).toEqual([])
  await stage.frame.locator('body').evaluate(body => {
    const fixture = document.createElement('div')
    const card = (name: string, x: number, under: string, over: string) => `
      <g class="${name}">
        <rect class="${name}-under" x="${x}" y="10" width="60" height="30" fill="#fff" stroke="#888" ${under} />
        <rect class="${name}-over" x="${x + 0.5}" y="10.5" width="59" height="29" fill="none" stroke="#c00" stroke-width="2" ${over} />
      </g>`
    fixture.innerHTML = `
      <svg width="900" height="60">
        ${card('solid', 10, '', 'stroke-dasharray="5 3"')}
        ${card('crossfade', 90, 'stroke-opacity="0.4"', 'stroke-dasharray="5 3" opacity="0.6"')}
        ${card('misaligned', 170, 'stroke-dasharray="5 3"', 'stroke-dasharray="5 3"')}
        ${card('dotted', 250, '', 'stroke-dasharray="1.5 3"')}
        ${card('solid-over', 330, 'stroke-dasharray="5 3"', '')}
        <rect class="apart-under" x="410" y="10" width="60" height="30" fill="#fff" stroke="#888" />
        <rect class="apart-over" x="490" y="10" width="60" height="30" fill="none" stroke="#c00" stroke-width="2" stroke-dasharray="5 3" />
        <rect class="aligned-under" x="570" y="10" width="60" height="30" fill="#fff" stroke="#888" stroke-dasharray="5 3" />
        <rect class="aligned-over" x="570" y="10" width="60" height="30" fill="none" stroke="#c00" stroke-width="2" stroke-dasharray="5 3" />
        <line class="crossing-under" x1="650" y1="40" x2="710" y2="10" stroke="#888" />
        <line class="crossing-over" x1="650" y1="10" x2="710" y2="40" stroke="#c00" stroke-dasharray="5 3" />
        <line class="calibrated-under" x1="730" y1="50" x2="830" y2="50" stroke="#888" />
        <line class="calibrated-over" x1="730" y1="30" x2="830" y2="30" stroke="#c00" pathLength="1" stroke-dasharray="0.05 0.03" />
      </svg>
      <svg width="900" height="60">
        <line class="short-under" x1="20" y1="10" x2="50" y2="10" stroke="#888" />
        <line class="long-over" x1="10" y1="10" x2="90" y2="10" stroke="#c00" stroke-dasharray="5 3" />
        <line class="equivalent-under" x1="110" y1="10" x2="210" y2="10" stroke="#888" stroke-dasharray="5 3 5 3" />
        <line class="equivalent-over" x1="110" y1="10" x2="210" y2="10" stroke="#c00" pathLength="1" stroke-dasharray="0.05 0.03" />
        <line class="capped-under" x1="230" y1="10" x2="330" y2="10" stroke="#888" stroke-width="2" stroke-linecap="round" stroke-dasharray="5 3" />
        <line class="capped-over" x1="230" y1="10" x2="330" y2="10" stroke="#c00" stroke-width="2" stroke-dasharray="5 3" />
        <circle class="covered-under" cx="370" cy="30" r="10" fill="none" stroke="#888" />
        <circle class="covered-over" cx="370" cy="30" r="11" fill="#fff" stroke="#c00" stroke-width="2" stroke-dasharray="5 3" />
        <g class="focused-card" data-projections-unit="" tabindex="0">
          <rect data-projections-edge="" x="410" y="10" width="60" height="30" fill="#fff" stroke="#888" />
          <rect data-projections-edge="" x="410.5" y="10.5" width="59" height="29" fill="none" stroke="#c00" stroke-width="2" stroke-dasharray="5 3" />
        </g>
      </svg>`
    fixture.style.cssText = 'position:absolute;top:0;left:0;z-index:10;background:#fff'
    body.append(fixture)
    // A unit with keyboard focus: the SDK's ring on its edges is exempt, as from the dashes probe.
    // `focusVisible` isn't in every TypeScript DOM library yet.
    const visibly: FocusOptions & {focusVisible: boolean} = {focusVisible: true}
    fixture.querySelector<SVGGElement>('.focused-card')?.focus(visibly)
  })
  const found = (await stage.measure<DashUnderlay[]>('dashUnderlays')).map(({element, under}) => `${element} over ${under}`)
  expect(found.toSorted()).toEqual(
    [
      'rect.solid-over over rect.solid-under',
      'rect.misaligned-over over rect.misaligned-under',
      'line.long-over over line.short-under',
      'line.capped-over over line.capped-under',
    ].toSorted(),
  )
})
