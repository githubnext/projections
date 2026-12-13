/** A rounded nested renderer frame as a capture drew it: its clipping box, in the frame's pixels, and its corner radius. */
export interface NestedFrame {
  x: number
  y: number
  width: number
  height: number
  radius: number
}
/** A half-open pixel box. */
export interface Zone {
  left: number
  top: number
  right: number
  bottom: number
}
export declare const nestedCornerNoiseLevels: number
export declare const cornerBleed: number
export declare function cornerZones(rects: readonly NestedFrame[]): Zone[]
export declare function sameNestedFrames(before: readonly NestedFrame[], after: readonly NestedFrame[]): boolean
export declare function onlyNestedCornerNoise(
  changed: {changes: readonly (readonly [x: number, y: number, levels: number])[]; complete: boolean},
  before: readonly NestedFrame[],
  after: readonly NestedFrame[],
): boolean
