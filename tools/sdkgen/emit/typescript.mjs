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
      '/** One fact of a domain schema or vocabulary: its owner, the fluency level that added it and its path under `data`. */',
      'export interface Fact {',
      '  /** The schema or vocabulary that declares it. */',
      '  readonly owner: string',
      '  /** The fluency level that added it. */',
      '  readonly since: number',
      '  /** Its keys under `data`, passing through lists of values. */',
      '  readonly path: readonly string[]',
      '}',
      '',
      '/** Each fact of the domain schemas and vocabularies (docs/contracts/fluency.md), by owner and then path. */',
      'export const facts: readonly Fact[] = [',
      ...contract.facts.map(fact => `  {owner: ${JSON.stringify(fact.owner)}, since: ${fact.since}, path: ${JSON.stringify(fact.path)}},`),
      ']',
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
