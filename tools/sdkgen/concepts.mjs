// The concept table in docs/contracts/extractors.md#sdk-consistency, from the contract's concepts: each SDK's names for
// each shared concept, or `— why` for a deliberate gap. packages/cli/test/extractor-sdks.test.mjs checks that each SDK
// declares the names its column gives.
import {constantName} from './contract.mjs'

export const conceptsPath = 'docs/contracts/extractors.md'
const start = '<!-- generated: sdk-concepts -->'
const end = '<!-- end generated: sdk-concepts -->'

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

/** `text` (the extractor contract) with its concept table regenerated. */
export function withConceptTable(text, contract) {
  const from = text.indexOf(start)
  const to = text.indexOf(end)
  if (from < 0 || to < from) throw new Error(`${conceptsPath} has no ${start} … ${end} region for the concept table`)
  return `${text.slice(0, from)}${conceptTable(contract)}${text.slice(to + end.length)}`
}
