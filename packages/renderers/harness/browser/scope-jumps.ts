/**
 * Whether a `scope-switch` failure is a jump the check read: items drawn at their new places in one frame. A waiver for a
 * scenario's known jump waives only these, so anything else the check reports (a switch that never lands) still fails.
 */
export const scopeJumpDetail = (detail: string): boolean =>
  /^Switching from .+?, \d+ items? jumps? to the new view's place in one frame rather than moving there: /u.test(detail)
