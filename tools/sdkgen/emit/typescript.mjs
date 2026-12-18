// The TypeScript SDK's generated modules (packages/sdk/src/extractor/constants): the contract's constants and shared
// messages, and the token estimator's weight tables.
import {constantName, header, literal, weightsHeader} from '../contract.mjs'

const directory = 'packages/sdk/src/extractor/constants'

/** A documentation comment, for a declaration at `indent`. */
const doc = (text, indent = '') => `${indent}/** ${text} */`

export function typescript(contract, weights) {
  return {
    [`${directory}/contract.generated.ts`]: [
      `// ${header}`,
      '',
      ...contract.constants.flatMap(constant => [
        doc(constant.description),
        `export const ${constantName('typescript', constant.name)} = ${literal(constant)}`,
      ]),
      '',
      '/** The shared protocol messages, by name, each with `{placeholder}`s that `fill()` fills. */',
      'export const messages = {',
      ...contract.messages.flatMap(message => [
        doc(`Said when ${message.when}.`, '  '),
        `  ${message.name}: ${JSON.stringify(message.template)},`,
      ]),
      '} as const',
      '',
    ],
    [`${directory}/token-weights.generated.ts`]: [
      `// ${weightsHeader}`,
      "import type {WeightTable} from '../token-classes.ts'",
      '',
      '/** Each token estimator version and its weight table. */',
      'export const tokenWeights: Readonly<Record<string, WeightTable>> = {',
      ...weights.map(([version, table]) => `  ${JSON.stringify(version)}: ${table},`),
      '}',
      '',
    ],
  }
}
