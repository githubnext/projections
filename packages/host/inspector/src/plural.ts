/** A fixed English word for one item and for any other count. */
export interface CountWords {
  one: string
  other: string
}

/** The inspector's counted words, each written out for one and for any other count: none is derived. */
export const countWords = {
  change: {one: 'change', other: 'changes'},
  step: {one: 'step', other: 'steps'},
  botUpdate: {one: 'bot update', other: 'bot updates'},
  check: {one: 'check', other: 'checks'},
  scenario: {one: 'scenario', other: 'scenarios'},
} as const satisfies Record<string, CountWords>

/** `3 scenarios`, `1 check`: a count and its words. */
export const plural = (count: number, words: CountWords) => `${count} ${count === 1 ? words.one : words.other}`
