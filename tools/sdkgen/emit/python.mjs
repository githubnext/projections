// The runner's Python module's generated modules (packages/cli/python/projections): the contract's constants and
// shared messages, and the token estimator's weight tables. Python 3.9, like the module.
import {constantName, header, literal, snake, weightsHeader} from '../contract.mjs'

const directory = 'packages/cli/python/projections'

export function python(contract, weights) {
  return {
    [`${directory}/_contract.py`]: [
      `# ${header}`,
      '"""The extractor SDK contract\'s constants and shared messages (packages/schemas/fixtures/sdk/contract.json)."""',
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
