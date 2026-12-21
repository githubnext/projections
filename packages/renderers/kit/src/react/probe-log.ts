/** Temporary #1522 probe: a timeline of the kit's paint acknowledgement, read by the browser probe. */
export function kitLog(...entry: unknown[]): void {
  const global = globalThis as {__kitlog?: unknown[]}
  ;(global.__kitlog ??= []).push([Math.round(performance.timeOrigin + performance.now()), ...entry])
}
