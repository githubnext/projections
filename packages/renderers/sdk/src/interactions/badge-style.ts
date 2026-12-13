// The annotation badges' stylesheet, scoped to one controller's overlay.
import {badgeDiamondInset, badgeDiamondPadding, badgeDiamondRadius, badgeDiamondSize} from '../constants.js'

/**
 * Each badge's tone sets its fill, edge, text and shadow as custom properties (`--pjb-*`), which a round badge paints
 * on itself and a diamond (`data-shape="diamond"`, a rule violation) on the square it turns 45° behind its count.
 */
export const badgeStyle = (scope: string) => `
.${scope} { position: fixed; left: 0; top: 0; width: 0; height: 0; overflow: visible; z-index: 2147483001; pointer-events: none; }
.${scope} > button {
  --pjb-fill: var(--projections-color-bg-subtle, #f6f8fa); --pjb-edge: var(--projections-color-border, #d1d9e0);
  --pjb-ink: var(--projections-color-fg-muted, #59636e); --pjb-shadow: var(--projections-shadow-sm, none);
  position: fixed; left: 0; top: 0; box-sizing: border-box; display: inline-flex; align-items: center; justify-content: center;
  min-width: var(--projections-label-height, 20px); height: var(--projections-label-height, 20px); margin: 0;
  padding: 0 calc(var(--projections-label-padding-x, 7px) - 1px);
  border: var(--projections-border-width, 1px) solid var(--pjb-edge); border-radius: var(--projections-label-radius, 9999px);
  background: var(--pjb-fill); color: var(--pjb-ink); box-shadow: var(--pjb-shadow);
  font-family: var(--projections-font-family, system-ui, sans-serif); font-size: var(--projections-label-font-size, 12px);
  font-weight: var(--projections-font-weight-semibold, 600); line-height: 1; font-variant-numeric: tabular-nums; white-space: nowrap;
  cursor: pointer; pointer-events: auto; user-select: none; -webkit-user-select: none;
}
/* Tones never use change colors, so markers don't read as added, removed, modified or moved. */
.${scope} > button[data-tone="attention"] {
  --pjb-edge: var(--projections-color-bg, #ffffff); --pjb-fill: var(--projections-color-accent-emphasis, #0969da);
  --pjb-ink: var(--projections-color-fg-on-emphasis, #ffffff);
}
.${scope} > button[data-tone="done"] { --pjb-edge: transparent; }
/* Subtle: quieter than neutral, a muted fill with no edge or shadow (never dashed, which means removed). */
.${scope} > button[data-tone="subtle"] {
  --pjb-edge: transparent; --pjb-shadow: none; --pjb-fill: var(--projections-color-surface-header, #e6e5df);
  --pjb-ink: var(--projections-color-fg-muted, #5c5e61);
}
/* A diamond: a square box (it grows with its count) holding a square turned 45°, its tips at the box's edges. */
.${scope} > button[data-shape="diamond"] {
  min-width: ${badgeDiamondSize}px; height: auto; aspect-ratio: 1; padding: 0 ${badgeDiamondPadding}px;
  border: none; border-radius: 0; background: none; box-shadow: none; isolation: isolate;
}
.${scope} > button[data-shape="diamond"]::after {
  content: ""; position: absolute; inset: ${badgeDiamondInset}px; z-index: -1; box-sizing: border-box;
  border: var(--projections-border-width, 1px) solid var(--pjb-edge); border-radius: ${badgeDiamondRadius}px;
  background: var(--pjb-fill); box-shadow: var(--pjb-shadow); transform: rotate(45deg);
}
.${scope} > button[data-dot]::before { content: ""; width: 6px; height: 6px; border-radius: 50%; background: currentColor; }
.${scope} > button:hover { filter: brightness(1.1); }
.${scope} > button:focus { outline: none; }
.${scope} > button:focus-visible:not([data-shape="diamond"]), .${scope} > button[data-shape="diamond"]:focus-visible::after {
  outline: var(--projections-focus-ring-width, 2px) solid var(--projections-color-focus, #0969da);
  outline-offset: var(--projections-focus-ring-offset, 2px);
}
.${scope} > button[hidden] { display: none; }
@media (forced-colors: active) {
  .${scope} > button, .${scope} > button[data-tone] { --pjb-edge: ButtonText; --pjb-fill: Highlight; --pjb-ink: HighlightText; forced-color-adjust: none; }
}
`
