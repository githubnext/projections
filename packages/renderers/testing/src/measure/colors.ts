// Colors as the probe reads them: one spelling per color, and how opaque one is.
import {channelMax, percentScale} from '../constants.js'

let canvas: CanvasRenderingContext2D | null | undefined

/** A 2D canvas context for reading colors and text, made once. */
export function canvasContext(): CanvasRenderingContext2D | null {
  canvas ??= document.createElement('canvas').getContext('2d')
  return canvas
}

/** Each value `normalizeColors` has spelled: a pure function of the text, read thousands of times by every check. */
const normalized = new Map<string, string>()

/** One spelling per color, so `color(srgb …)` from `color-mix()` and `rgb(…)` of the same color compare equal. */
export function normalizeColors(value: string): string {
  if (!value.includes('(')) return value
  const known = normalized.get(value)
  if (known !== undefined) return known
  const context = canvasContext()
  if (!context) return value
  const spelled = value.replaceAll(/\b(?:rgba?|hsla?|color|oklab|oklch|lab|lch)\([^()]*\)/gu, color => {
    // Canvas keeps `color(srgb …)` as written; spell it as rgba first.
    const srgb = /^color\(srgb\s+([\d.e-]+)\s+([\d.e-]+)\s+([\d.e-]+)(?:\s*\/\s*([\d.e-]+))?\)$/u.exec(color)
    const input = srgb
      ? `rgba(${[srgb[1], srgb[2], srgb[3]].map(channel => Math.round(Number(channel) * channelMax)).join(', ')}, ${srgb[4] ?? 1})`
      : color
    context.fillStyle = '#000'
    context.fillStyle = input
    // Alpha to two decimals: 0.7 and 0.701961 (179/255) are one color.
    return context.fillStyle.replace(
      /rgba\(([^)]*), ([\d.]+)\)/u,
      (_, rgb: string, alpha: string) => `rgba(${rgb}, ${Number(alpha).toFixed(2)})`,
    )
  })
  normalized.set(value, spelled)
  return spelled
}

export function colorAlpha(color: string): number {
  if (!color || color === 'transparent' || color === 'none') return 0
  const slash = /\/\s*([\d.]+)(%?)\s*\)$/u.exec(color)
  if (slash) return slash[2] ? Number(slash[1]) / percentScale : Number(slash[1])
  const rgba = /^rgba\([^,]+,[^,]+,[^,]+,\s*([\d.]+)\s*\)$/u.exec(color)
  return rgba ? Number(rgba[1]) : 1
}
