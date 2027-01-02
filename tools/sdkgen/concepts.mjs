// The concept table in docs/contracts/extractor-sdks.md#sdk-consistency, from the contract's concepts: each SDK's names for
// each shared concept, or `— why` for a deliberate gap. packages/cli/test/extractor-sdks.test.mjs checks that each SDK
// declares the names its column gives.
import {constantName} from './contract.mjs'

export const conceptsPath = 'docs/contracts/extractor-sdks.md'
const start = '<!-- generated: sdk-concepts -->'
const end = '<!-- end generated: sdk-concepts -->'
const tierStart = '<!-- generated: sdk-tiers -->'
const tierEnd = '<!-- end generated: sdk-tiers -->'

/** One cell: its names in backticks, or the gap's reason after a dash. */
function cell(names) {
  return Array.isArray(names) ? names.map(name => `\`${name}\``).join(', ') : `— ${names.gap}`
}

/** A concept's cells, one per SDK in the table's order. */
function cells(concept, languages) {
  if ('constants' in concept) {
    return languages.map(({language}) => {
      const gap = concept.gaps?.[language]
      return gap ? {gap} : concept.constants.map(name => constantName(language, name))
    })
  }
  return languages.map(({language}) => concept.cells[language])
}

/** The table, between its markers. */
export function conceptTable(contract) {
  const {languages, concepts} = contract
  return [
    start,
    '<!-- prettier-ignore -->',
    `| Concept | ${languages.map(({title}) => title).join(' | ')} |`,
    `|---|${languages.map(() => '---|').join('')}`,
    ...concepts.map(concept => `| ${concept.concept} | ${cells(concept, languages).map(cell).join(' | ')} |`),
    // The formatter ends a table with a blank line.
    '',
    end,
  ].join('\n')
}

/** The conformance suite's tiers and their families, between their markers. */
export function tierTable({tiers, families}) {
  const named = tier => families.filter(family => family.tier === tier.name).map(family => `\`${family.name}\``)
  return [
    tierStart,
    '<!-- prettier-ignore -->',
    '| Tier | Families |',
    '|---|---|',
    ...tiers.map(tier => `| \`${tier.name}\`${tier.required ? ' (required)' : ''} | ${named(tier).join(', ') || '— none yet'} |`),
    '',
    tierEnd,
  ].join('\n')
}

/** `text` with the region between `from` and `to` replaced by `table`. */
function region(text, from, to, table) {
  const at = text.indexOf(from)
  const until = text.indexOf(to)
  if (at < 0 || until < at) throw new Error(`${conceptsPath} has no ${from} … ${to} region`)
  return `${text.slice(0, at)}${table}${text.slice(until + to.length)}`
}

/** `text` (the extractor contract) with its concept and tier tables regenerated. */
export function withConceptTable(text, contract) {
  return region(region(text, start, end, conceptTable(contract)), tierStart, tierEnd, tierTable(contract))
}
