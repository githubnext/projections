// The runs of separators in data text that a browser's own line breaking may break inside (`joinedRuns`).

/** A run of two or more separators, without spaces: `--`, `::`, `__`, `../`. */
const separatorRun = /[_./\-,:]{2,}/gu

/** One part of a segment (`joinedRuns`): its text, and whether it is a run of separators set whole. */
export interface SegmentPart {
  /** The part's text. */
  text: string
  /** Whether it is a run of two or more separators, set whole. */
  joined: boolean
}

/**
 * `segment` (one of `textSegments`) in parts, each run of two or more separators (`--`, `::`, `__`) a part of its own,
 * `joined`. `textBreaks` never breaks inside such a run, but a browser's own line breaking may (Chromium breaks
 * `--body-file` between its hyphens), so `BreakableText` sets each one whole. Joined, the parts are `segment`; a
 * segment with no such run is one part.
 */
export function joinedRuns(segment: string): SegmentPart[] {
  const parts: SegmentPart[] = []
  let start = 0
  for (const match of segment.matchAll(separatorRun)) {
    if (match.index > start) parts.push({text: segment.slice(start, match.index), joined: false})
    parts.push({text: match[0], joined: true})
    start = match.index + match[0].length
  }
  if (start < segment.length || !parts.length) parts.push({text: segment.slice(start), joined: false})
  return parts
}
