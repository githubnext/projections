// The check that content scrolls clear of the stage's foot, where the host overlays its floating legend and summary
// (`stage-inset-bottom`): probe calls `footClear`, `scrollStage`, `footTarget` and `revealed`.
import type {ComparisonMode} from '@githubnext/projections-renderer-sdk/protocol'
import type {FootClearMeasurement, FootTarget, RevealedItem, StageSubject} from '../../types.js'
import type {CheckDriver} from '../catalog.js'
import {footBar, footFrame, footZoomSteps, frameSlack, revealWait} from '../../constants.js'
import {Passed, Skip, limit, primaryMode, type Checks} from '../support.js'

const documentFix =
  "pad the content's end by the stage's bottom padding (the kit's ContentView or class pk-stage pads it by " +
  '--pk-stage-padding-bottom, the larger of the stage padding and the stage-inset-bottom) and keep the last card inside it.'
const fittedFix =
  "keep the fitted drawing clear of what the host overlays at the foot: pad its foot with the kit's useCoveredPadding " +
  '(--pk-fit-bottom) and, drawn larger than its fit, useScrolledPadding, so its last row scrolls clear.'
const revealFix =
  'give the scroller that reveals it a scroll-padding-bottom of at least the stage-inset-bottom (the kit sets the ' +
  "document's, and a kit graph canvas its own), so the SDK's reveal brings an item clear of the foot."

/** The kit's zoom action (`zoomControls`), which `foot-clear` takes to zoom a fitted drawing in. */
const zoomIn = 'zoom-in'

/** The band the host keeps at the foot, CSS px: the bar, the gap it floats above the edge, and as much again above it. */
const footInset = footBar.height + footBar.lift + footBar.lift

/**
 * The theme tokens of a host that floats a summary bar over the foot of a frame `width` wide and `height` tall: the
 * band it keeps below the content (`stage-inset-bottom`, the bar and twice its lift) and the bar's rectangle across the
 * frame (`stage-cover`), as the Inspector viewer and the gallery send.
 */
function footTokens(width: number, height: number): Record<string, string> {
  const y = height - footBar.lift - footBar.height
  return {'stage-inset-bottom': `${footInset}px`, 'stage-cover': `0 ${y} ${width} ${footBar.height}`}
}

/** The diff when the renderer offers one, else the mode a host presents a comparison in; an extraction as it is. */
function presentation(subject: StageSubject, modes: readonly ComparisonMode[]): {comparisonMode?: ComparisonMode} {
  if (subject.mode === 'comparison' && modes.includes('diff')) return {comparisonMode: 'diff'}
  return primaryMode(subject, modes)
}

/** A failure when the lowest content shown ends under the host's band at the foot, past the slack rounding takes. */
function underFoot(measured: FootClearMeasurement, where: string, fix: string): string[] {
  const {lowest, line, inset} = measured
  if (!lowest || lowest.bottom <= line + frameSlack) return []
  return [
    `${where}, ${lowest.element} ends ${lowest.bottom}px from the frame's top, ${Math.round(lowest.bottom - line)}px under ` +
      `what the host overlays at its foot (the ${inset}px below ${line}px: stage-inset-bottom); ${fix}`,
  ]
}

/**
 * Zooms a fitted drawing in through the renderer's zoom action, a step at a time, until its canvas scrolls vertically;
 * what it measures then, or `undefined` when the driver can't act or the renderer has no zoom action, or it never
 * scrolls (a wide drawing in a narrow frame reaches the most zoom first).
 */
async function zoomedIn(driver: CheckDriver): Promise<FootClearMeasurement | undefined> {
  const {controls} = await driver.state()
  if (!driver.action || !controls.some(control => control.id === zoomIn && control.type === 'action')) return undefined
  for (let step = 0; step < footZoomSteps; step++) {
    await driver.action(zoomIn)
    await driver.measure('settle')
    const measured = await driver.measure<FootClearMeasurement>('footClear')
    if (measured.scrolls) return measured
  }
  return undefined
}

/**
 * Scrolled to its start, the unit that ends nearest under the foot, selected by the host, is revealed clear of it:
 * the SDK's reveal keeps to the scroller's scroll padding, so one the band hides is scrolled up out of it.
 */
async function revealFailures(driver: CheckDriver, where: string): Promise<string[]> {
  await driver.measure('scrollStage', 'start')
  await driver.measure('settle')
  const target = await driver.measure<FootTarget | null>('footTarget')
  if (target === null) return []
  await driver.select(target.id)
  await driver.sleep(revealWait)
  await driver.measure('settle')
  const {bottom, foot} = await driver.measure<RevealedItem>('revealed', target.id)
  await driver.select(null)
  if (bottom === null) {
    return [
      `${where}, selecting "${target.id}" from the host leaves nothing drawn for it, so it isn't revealed at all; keep the selected item drawn, and ${revealFix}`,
    ]
  }
  if (bottom === undefined || foot === undefined || bottom <= foot + frameSlack) return []
  return [
    `${where}, selecting "${target.id}" from the host (ending ${target.bottom}px from the frame's top, under its foot) ` +
      `leaves it ending ${bottom}px from the top, ${Math.round(bottom - foot)}px under what the host overlays below ${foot}px; ${revealFix}`,
  ]
}

/** One frame's failures: the content's end at rest or scrolled to its end, zoomed in for a fitted drawing, and a reveal. */
async function frameFailures(driver: CheckDriver, where: string): Promise<{failures: string[]; drawn: boolean; notes: string[]}> {
  await driver.measure('settle')
  const rest = await driver.measure<FootClearMeasurement>('footClear')
  const failures: string[] = []
  const notes: string[] = []
  // Without the band it was sent, the frame's foot can't be told from its end: nothing measured would mean anything.
  if (Math.abs(rest.inset - footInset) > frameSlack) {
    const failure =
      `${where}, the frame was sent a stage-inset-bottom of ${footInset}px but its document reads ${rest.inset}px ` +
      '(--projections-stage-inset-bottom), so what the host overlays at its foot is unknown: a check driver passes ' +
      "load's tokens to the frame (StageLoad.tokens), and a renderer keeps the host's theme tokens on its root."
    return {failures: [failure], drawn: true, notes}
  }
  if (rest.fitted === undefined) {
    await driver.measure('scrollStage', 'end')
    await driver.measure('settle')
    const end = await driver.measure<FootClearMeasurement>('footClear')
    failures.push(...underFoot(end, `${where}, scrolled to its end`, documentFix))
    failures.push(...(await revealFailures(driver, where)))
    return {failures, drawn: end.lowest !== undefined, notes}
  }
  // Fitted, the drawing keeps clear of the foot; one that opens at the text floor scrolls clear of it (zoomed, below).
  if (!rest.scrolls) failures.push(...underFoot(rest, `${where}, fitted (${rest.fitted})`, fittedFix))
  if (rest.zoom === undefined) return {failures, drawn: rest.lowest !== undefined, notes}
  const zoomed = rest.scrolls ? rest : await zoomedIn(driver)
  if (!zoomed) {
    notes.push(
      `${where}: ${rest.fitted} wasn't zoomed in until it scrolls (no zoom-in action, or it never scrolls), so only its fit was measured.`,
    )
    return {failures, drawn: rest.lowest !== undefined, notes}
  }
  await driver.measure('scrollStage', 'end')
  await driver.measure('settle')
  const end = await driver.measure<FootClearMeasurement>('footClear')
  failures.push(...underFoot(end, `${where}, zoomed in (zoom ${end.zoom ?? zoomed.zoom}) and scrolled to its end`, fittedFix))
  failures.push(...(await revealFailures(driver, `${where}, zoomed in`)))
  return {failures, drawn: rest.lowest !== undefined, notes}
}

export const footClearChecks: Pick<Checks, 'foot-clear'> = {
  async 'foot-clear'(driver, subject, {modes, phoneWidth}) {
    const failures: string[] = []
    const notes: string[] = []
    let drawn = false
    const frames = [
      {width: footFrame.width, height: footFrame.height},
      {width: phoneWidth, height: footFrame.phoneHeight},
    ]
    for (const {width, height} of frames) {
      await driver.load(subject, {progress: 1, width, height, tokens: footTokens(width, height), ...presentation(subject, modes)})
      const found = await frameFailures(driver, `At ${width} by ${height}px`)
      failures.push(...found.failures)
      notes.push(...found.notes)
      drawn ||= found.drawn
    }
    if (!drawn) throw new Skip('The renderer draws no content to keep clear of the foot.')
    if (!failures.length && notes.length) throw new Passed(notes)
    return failures.slice(0, limit)
  },
}
