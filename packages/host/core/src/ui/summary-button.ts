/** A summary figure's button. Pressed (a filter on) and keyboard focus are drawn by projector.css (`.ph-summary-button`). */
export const figureButtonBase =
  'ph-summary-button pj:inline-flex pj:h-5 pj:shrink-0 pj:items-center pj:rounded-sm pj:px-1 pj:whitespace-nowrap pj:transition-colors pj:focus-visible:outline-hidden'
export const figureButton = `${figureButtonBase} pj:hover:bg-accent pj:hover:text-foreground`
/** A summary figure in a static medium, where it is text rather than a button: the button's box, so it sits the same. */
export const figureStill = 'pj:inline-flex pj:h-5 pj:shrink-0 pj:items-center pj:px-1 pj:whitespace-nowrap'
