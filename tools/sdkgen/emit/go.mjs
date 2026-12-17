// The Go SDK's generated files (packages/extractors/sdk-go/extractor): the contract's constants and shared messages,
// and the token estimator's weight tables. Written as gofmt writes them, which CI's gofmt check holds them to.
import {constantName, header, literal, pascal, weightsHeader} from '../contract.mjs'

const directory = 'packages/extractors/sdk-go/extractor'

/** `Name is <description>`, Go's documentation form. */
const is = (name, description) => `// ${name} is ${description.slice(0, 1).toLowerCase()}${description.slice(1)}`

export function go(contract, weights) {
  for (const [, table] of weights) {
    if (table.includes('`')) throw new Error('a weight table holds a backtick, which a Go raw string cannot')
  }
  return {
    [`${directory}/contract.go`]: [
      `// ${header}`,
      '',
      'package extractor',
      '',
      ...contract.constants.flatMap(constant => {
        const name = constantName('go', constant.name)
        return [is(name, constant.description), `const ${name} = ${literal(constant)}`, '']
      }),
      // The shared protocol messages, each with {placeholder}s that fill fills.
      ...contract.messages.flatMap(message => {
        const name = `message${pascal(message.name)}`
        return [`// ${name} is said when ${message.when}.`, `const ${name} = ${JSON.stringify(message.template)}`, '']
      }),
    ],
    [`${directory}/token_weights.go`]: [
      `// ${weightsHeader}`,
      '',
      'package extractor',
      '',
      '// tokenWeights holds each token estimator version and its weight table, as JSON.',
      'var tokenWeights = map[string]string{',
      ...weights.map(([version, table]) => `\t${JSON.stringify(version)}: \`${table}\`,`),
      '}',
      '',
    ],
  }
}
