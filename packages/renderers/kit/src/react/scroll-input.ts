// Input by which a person scrolls a view themselves: what ends a view's opening placement (`useScrollAnchor`,
// `useOpeningReveal`).

/** The events a person scrolls a view with. */
export const inputEvents = ['wheel', 'pointerdown', 'touchstart', 'keydown'] as const

/** The keys that scroll a view: any other key press is no scroll. */
export const scrollKeys = new Set(['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageUp', 'PageDown', 'Home', 'End', ' '])
