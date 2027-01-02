// The Go SDK's generated files (packages/extractors/sdk-go/extractor): the contract's constants, shared messages and
// facts, and the token estimator's weight tables. The messages about pipelines and extensions go to the package that says them,
// extractor/pipeline. Written as gofmt writes them, which CI's gofmt check holds them to.
import {constantName, header, literal, pascal, weightsHeader} from '../contract.mjs'

const directory = 'packages/extractors/sdk-go/extractor'

/** The messages extractor/pipeline says: a pipeline's and the extension conformance harness's. */
const pipelineMessage = /^(?:stage|extension|wellFormed)[A-Z]/u

/** Each of `messages` as an unexported constant, with {placeholder}s that say fills. */
const messageConstants = messages =>
  messages.flatMap(message => {
    const name = `message${pascal(message.name)}`
    return [`// ${name} is said when ${message.when}.`, `const ${name} = ${JSON.stringify(message.template)}`, '']
  })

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
      ...messageConstants(contract.messages.filter(message => !pipelineMessage.test(message.name))),
      '// fact is one fact of a domain schema or vocabulary: its owner, the fluency level that added it and its path under',
      '// data.',
      'type fact struct {',
      '\towner string',
      '\tsince int',
      '\tpath  []string',
      '}',
      '',
      '// facts is each fact of the domain schemas and vocabularies (docs/contracts/fluency.md), by owner and then path.',
      'var facts = []fact{',
      ...contract.facts.map(
        fact => `\t{${JSON.stringify(fact.owner)}, ${fact.since}, []string{${fact.path.map(key => JSON.stringify(key)).join(', ')}}},`,
      ),
      '}',
      '',
    ],
    [`${directory}/pipeline/contract.go`]: [
      `// ${header}`,
      '',
      'package pipeline',
      '',
      ...messageConstants(contract.messages.filter(message => pipelineMessage.test(message.name))),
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
