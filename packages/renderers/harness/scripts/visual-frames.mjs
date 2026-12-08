// What the visual baseline (`visual.mjs`) draws of each scenario: its widths, themes and frames. It imports nothing, so
// `tools visual-diff`'s tests read it without a browser.

/** The frame widths drawn, CSS px: a desktop window (Playwright's Desktop Chrome) and a phone. */
export const visualWidths = [1280, 390]
export const visualThemes = ['light', 'dark']

/**
 * The frames a scenario draws: one for an extraction; for a comparison, the diff when declared, the animation at its
 * start, middle and end, and each held pane of side by side (or swipe). `modes` are the renderer's declared comparison modes.
 */
export function visualFrames(subject, modes) {
  if (subject !== 'comparison') return [{name: 'extraction', load: {progress: 1}}]
  const frames = []
  if (modes.includes('diff')) frames.push({name: 'diff', load: {progress: 1, comparisonMode: 'diff'}})
  if (modes.includes('animated')) {
    for (const progress of [0, 0.5, 1]) {
      frames.push({name: `animated-${progress}`, load: {progress: 0, comparisonMode: 'animated'}, seek: progress})
    }
  }
  // Side by side and swipe hold the same two panes, highlighted as a host holds them (`pane-marks` loads them so too).
  const paned = modes.find(mode => mode === 'side-by-side' || mode === 'swipe')
  if (paned) {
    frames.push({name: 'pane-before', load: {progress: 0, highlighting: 1, comparisonMode: paned, pane: 'before'}})
    frames.push({name: 'pane-after', load: {progress: 1, highlighting: 1, comparisonMode: paned, pane: 'after'}})
  }
  return frames
}
