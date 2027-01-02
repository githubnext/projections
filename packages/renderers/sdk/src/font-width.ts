// The width of text in the bundled faces (Projector Sans and Projector Mono), from their generated metrics: what the kit
// measures text with until the font that draws it is available, and wherever nothing can measure.
import {defaultFontWeight, fallbackCharacterEm, fontMetricsUnits} from './constants.js'
import {fontMetrics, fontMetricsWeights, kernedRange, kernStep, type FaceMetrics} from './font-metrics.generated.js'

/** Which bundled face text is drawn in: Projector Sans or Projector Mono. */
export type BundledFace = 'sans' | 'mono'

/** How text is drawn, for `bundledTextWidth`. */
export interface BundledTextStyle {
  /** The face. */
  face: BundledFace
  /** Its size, in CSS pixels. */
  size: number
  /** Its weight: the nearest the tokens define is used (400, 500, 600 or 700). 400 when left out. */
  weight?: number | undefined
  /** `tabular` where the text is set `font-variant-numeric: tabular-nums`; `proportional` (the default) otherwise. */
  numbers?: 'proportional' | 'tabular' | undefined
}

const graphemes = new Intl.Segmenter(undefined, {granularity: 'grapheme'})
/**
 * A grapheme drawn wide: an emoji (a pictograph, a flag's regional indicators, or one presented as emoji: a keycap), or a
 * character Unicode's East Asian Width (UAX #11) gives as Wide or Fullwidth. By block: Hangul Jamo and its extension A;
 * the angle brackets; CJK radicals and symbols, kana, bopomofo, enclosed CJK and the CJK ideographs through Yi; Hangul
 * syllables; compatibility ideographs; vertical, compatibility and small forms; fullwidth forms; ideographic symbols;
 * Tangut and Khitan; the kana supplements and Nushu; Tai Xuan Jing; the enclosed ideographic supplement; and the
 * supplementary ideographic planes.
 */
const wide =
  /[\p{Extended_Pictographic}\p{Regional_Indicator}\uFE0F\u20E3\u1100-\u115F\uA960-\uA97F\u2329\u232A\u2E80-\u303E\u3041-\u3247\u3250-\uA4CF\uAC00-\uD7A3\uF900-\uFAFF\uFE10-\uFE19\uFE30-\uFE6B\uFF01-\uFF60\uFFE0-\uFFE6\u{16FE0}-\u{16FFF}\u{17000}-\u{18DFF}\u{1AFF0}-\u{1B2FF}\u{1D300}-\u{1D356}\u{1F200}-\u{1F248}\u{20000}-\u{3FFFD}]/u
/** A grapheme with nothing to draw: only default-ignorable characters (a zero-width space or joiner, a soft hyphen). */
const invisible = /^\p{Default_Ignorable_Code_Point}+$/u
const decoded = new Map<string, Int8Array>()
const digit = /^\d$/u

/** A weight the metrics hold. */
type MetricsWeight = (typeof fontMetricsWeights)[number]

/** The nearest weight the metrics hold to `weight`. */
function nearestWeight(weight: number): MetricsWeight {
  const [first] = fontMetricsWeights
  return fontMetricsWeights.reduce<MetricsWeight>(
    (best, candidate) => (Math.abs(candidate - weight) < Math.abs(best - weight) ? candidate : best),
    first,
  )
}

/** A face's kerning matrix, decoded once. */
function kerningOf(key: string, metrics: FaceMetrics): Int8Array {
  const known = decoded.get(key)
  if (known) return known
  const bytes = Uint8Array.from(atob(metrics.kerning), character => character.charCodeAt(0))
  const matrix = new Int8Array(bytes.buffer)
  decoded.set(key, matrix)
  return matrix
}

/** The kerning between two characters, in thousandths of an em: none outside printable ASCII. */
function kern(matrix: Int8Array, first: string, second: string): number {
  const row = (first.codePointAt(0) ?? 0) - kernedRange.first
  const column = (second.codePointAt(0) ?? 0) - kernedRange.first
  if (matrix.length === 0 || row < 0 || column < 0 || row >= kernedRange.count || column >= kernedRange.count) return 0
  return (matrix[row * kernedRange.count + column] ?? 0) * kernStep
}

/**
 * The width of `text`, in CSS pixels, drawn in a bundled face (`style`): each grapheme's advance, a two-character
 * ligature's width in place of its two characters, and the kerning between printable ASCII characters. A grapheme the
 * face lacks takes a fallback width (`fallbackCharacterEm`): 1.25 em for a wide one, else the face's widest advance; one
 * made only of default-ignorable characters (a zero-width space, a soft hyphen) takes none.
 * The same on every machine, in a browser, a worker or Node, before any font loads.
 */
export function bundledTextWidth(text: string, style: BundledTextStyle): number {
  const weight = nearestWeight(style.weight ?? defaultFontWeight)
  const metrics = fontMetrics[style.face][weight]
  const matrix = kerningOf(`${style.face}:${weight}`, metrics)
  const widest = Math.max(...Object.values(metrics.advance))
  const tabular = style.numbers === 'tabular'
  const advance = (character: string) => (tabular ? metrics.tabular[character] : undefined) ?? metrics.advance[character]
  // Tabular figures are spaced evenly: a digit is never kerned against what is beside it.
  const kerned = (first: string | undefined, second: string) =>
    first === undefined || (tabular && (digit.test(first) || digit.test(second))) ? 0 : kern(matrix, first, second)
  // Composed first, so a decomposed accent (`e` and U+0301) measures as the face's own `é`.
  const units = [...graphemes.segment(text.normalize('NFC'))].map(part => part.segment)
  let total = 0
  let previous: string | undefined
  for (let index = 0; index < units.length; index++) {
    const unit = units[index] ?? ''
    const next = units[index + 1]
    const ligature = next === undefined ? undefined : metrics.ligatures[unit + next]
    if (ligature !== undefined) {
      total += ligature + kerned(previous, unit)
      previous = next
      index++
      continue
    }
    if (invisible.test(unit)) {
      previous = undefined
      continue
    }
    const known = advance(unit)
    if (known === undefined) {
      total += wide.test(unit) ? fallbackCharacterEm.wide * fontMetricsUnits : widest
      previous = undefined
      continue
    }
    total += known + kerned(previous, unit)
    previous = unit
  }
  return (total / fontMetricsUnits) * style.size
}
