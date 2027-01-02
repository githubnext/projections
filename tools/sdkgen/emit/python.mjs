// The runner's Python module's generated modules (packages/cli/python/projections): the contract's constants, shared
// messages and facts, and the token estimator's weight tables. Python 3.9, like the module.
import {constantName, header, literal, snake, weightsHeader} from '../contract.mjs'

const directory = 'packages/cli/python/projections'

/** A Python tuple of `items`, already literals: one item's keeps its trailing comma. */
const tuple = items => (items.length === 1 ? `(${items[0]},)` : `(${items.join(', ')})`)

export function python(contract, weights) {
  return {
    [`${directory}/_contract.py`]: [
      `# ${header}`,
      '"""The extractor SDK contract\'s constants, shared messages and facts (packages/schemas/fixtures/sdk/contract.json)."""',
      '',
      ...contract.constants.flatMap(constant => [
        `#: ${constant.description}`,
        `${constantName('python', constant.name)} = ${literal(constant)}`,
      ]),
      '',
      '# The shared protocol messages, by name, each with `{placeholder}`s that `_fill` fills.',
      'MESSAGES = {',
      ...contract.messages.flatMap(message => [
        `    # Said when ${message.when}.`,
        `    ${JSON.stringify(snake(message.name))}: ${JSON.stringify(message.template)},`,
      ]),
      '}',
      '',
      '# Each fact of the domain schemas and vocabularies (docs/contracts/fluency.md), by owner and then path: the schema or',
      '# vocabulary that declares it, the fluency level that added it and its keys under `data`.',
      'FACTS = (',
      ...contract.facts.map(
        fact => `    (${JSON.stringify(fact.owner)}, ${fact.since}, ${tuple(fact.path.map(key => JSON.stringify(key)))}),`,
      ),
      ')',
      '',
    ],
    [`${directory}/_token_weights.py`]: [
      `# ${weightsHeader}`,
      '# Each token estimator version and its weight table, as JSON.',
      'TOKEN_WEIGHTS = {',
      ...weights.map(([version, table]) => `    ${JSON.stringify(version)}: ${JSON.stringify(table)},`),
      '}',
      '',
    ],
  }
}
