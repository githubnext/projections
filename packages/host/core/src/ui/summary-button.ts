/** A summary figure's button. Pressed (a filter on) and keyboard focus are drawn by projector.css (`.ph-summary-button`). */
export const figureButtonBase =
  'ph-summary-button pj:inline-flex pj:h-5 pj:shrink-0 pj:items-center pj:rounded-sm pj:px-1 pj:whitespace-nowrap pj:transition-colors pj:focus-visible:outline-hidden'
export const figureButton = `${figureButtonBase} pj:hover:bg-accent pj:hover:text-foreground`
/**
 * A summary figure in a static medium, where it is text rather than a button: the button's box, so it sits the same on
 * one line. Narrower than its words (a long fact or noun in a narrow image), it wraps them, breaking a word longer than
 * the line, and grows taller, rather than run past the bar's edge, where the bar would cut it off. Its words (`ph-cap`,
 * trimmed to the cap height and baseline) keep the room a row of 20px leaves above and below a capital, however many
 * lines they take, so a wrapped figure's last line clears the next row as a one-line figure does.
 */
export const figureStill =
  'pj:inline-flex pj:min-h-5 pj:min-w-0 pj:items-center pj:px-1 pj:whitespace-normal pj:wrap-break-word pj:*:min-w-0 pj:[&>.ph-cap]:py-[calc((1.25rem_-_1cap)/2)]'
/**
 * The box of a fixed figure at the bar's end (`data-summary-fixed`): in a static medium as wide as its words on one line,
 * so it takes the same room beside the figures, yet narrower when the bar is, its words wrapping (`figureStill`).
 */
export const fixedFigure = (still: boolean) => (still ? 'pj:flex pj:w-max pj:min-w-0' : 'pj:flex pj:shrink-0')
