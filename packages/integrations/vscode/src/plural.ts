/** A fixed English word for one item and for any other count. */
export interface CountWords {
  one: string
  other: string
}

/** The labels' counted words, each written out for one and for any other count: none is derived. */
export const countWords = {
  change: {one: 'change', other: 'changes'},
  commit: {one: 'commit', other: 'commits'},
  file: {one: 'file', other: 'files'},
  hour: {one: 'hour', other: 'hours'},
  minute: {one: 'minute', other: 'minutes'},
  otherTab: {one: 'other tab', other: 'other tabs'},
  projection: {one: 'projection', other: 'projections'},
  year: {one: 'year', other: 'years'},
} as const satisfies Record<string, CountWords>

/** `3 files`, `1 commit`: a count and its words. */
export const plural = (count: number, words: CountWords) => `${count} ${count === 1 ? words.one : words.other}`
