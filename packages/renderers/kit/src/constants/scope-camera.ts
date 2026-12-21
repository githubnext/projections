// How the view follows a scope switch (`react/scope-camera.ts`).

/** The least the view moves across a scope switch, CSS px, for it to move there: less is rounding, drawn in place. */
export const cameraLeastMovePx = 0.5
/**
 * The longest the drawing is held where a scope switch left it, ms, should the cards' move not start: longer than the
 * longest view change (`viewChangeLongestMs`).
 */
export const cameraHoldMs = 1500
