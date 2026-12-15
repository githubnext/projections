// The code breakdown renderer's fixed values: what a bar stacks, in which theme color, and how its numbers read.
import type {ThemeTokenName} from '@githubnext/projections-sdk/renderer'

/** A segment's width is its share of its bar: 0 to this. */
export const PERCENT = 100

/** A line count's segment of a bar: the entity data field it reads, its words and its theme color. */
export interface Segment {
  key: 'proved' | 'mutationChecked' | 'propertyTested' | 'unverified' | 'test' | 'other'
  label: string
  token: ThemeTokenName
  /** Drawn hatched as well as in its color, so it reads without color too. */
  hatched?: true
}

/**
 * The segments a bar stacks, left to right: product code by how far it is verified, strongest first, then tests, then
 * everything else. Product is the blue family (`chart-1`, `chart-6`, `chart-8`) with proved in teal (`chart-2`),
 * hatched; tests pink (`chart-3`); other the neutral `color-border-emphasis` the palette reserves for "other". None is
 * a change hue.
 */
export const SEGMENTS: readonly Segment[] = [
  {key: 'proved', label: 'Product, proved by Verus', token: 'chart-2', hatched: true},
  {key: 'mutationChecked', label: 'Product, mutation-checked', token: 'chart-8'},
  {key: 'propertyTested', label: 'Product, property-tested', token: 'chart-6'},
  {key: 'unverified', label: 'Product, unverified', token: 'chart-1'},
  {key: 'test', label: 'Test', token: 'chart-3'},
  {key: 'other', label: 'Other: fixtures, docs, tooling… (counted, not in bars)', token: 'color-border-emphasis'},
]

/** The view's sections in order; a section the extraction names that isn't here comes after them. */
export const GROUP_ORDER = ['Core', 'Comparators', 'Renderers', 'Extractors', 'Hosts and integrations', 'Tooling', 'Examples', 'Repository']

/** The words for an `other` line's kind, by the extraction's key. */
export const OTHER_KIND_WORDS: Readonly<Record<string, string>> = {
  fixtures: 'fixtures',
  generated: 'generated',
  vendored: 'vendored',
  docs: 'docs',
  config: 'config',
  tooling: 'tooling',
  examples: 'examples',
  stories: 'stories',
  benchmarks: 'benchmarks',
  assets: 'assets',
}

/** A ratio's denominator: test lines per this many product lines. */
export const PER_HUNDRED = 100

/** A percentage below this shows one decimal (`0.7%`); from it, a whole number (`42%`). */
export const DECIMAL_BELOW_PERCENT = 10

/** Where a step's mixed breakdown switches from Before's words (its languages) to After's. */
export const HALFWAY = 0.5

/** How many of its kinds an area's other lines name in their note. */
export const OTHER_NOTE_KINDS = 2
