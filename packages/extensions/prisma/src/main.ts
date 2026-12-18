// The extractor process: what runs @githubnext/projections-prisma, or a team's extension built on it, under Projections' custom
// extractor protocol. `@githubnext/projections-sdk/extractor`, which reads the request and writes the result, is the
// module the runner preloads into an extractor it runs with `node`.
import {fail, readRequest, result} from '@githubnext/projections-sdk/extractor'
import type {Passes} from '@githubnext/projections-sdk/decomposition'
import type {Analysis} from './items.ts'
import {defaults, extract} from './passes.ts'
import type {Options} from './read.ts'

/**
 * Run a build as an extractor process: read the request on stdin, read (or, with `inputs.emit`, emit) the revision's
 * contract, and write the extraction to stdout. A failure exits nonzero, its first line on stdout's failure report and
 * all of it on stderr. `compose` gets the definition's options and returns the passes; by default, the extension's.
 */
export async function main(compose: (options: Options) => Passes<Analysis> = defaults): Promise<void> {
  try {
    const request = readRequest()
    const {protocolVersion: _version, ...fields} = await extract(
      {root: request.root, files: request.files(), inputs: request.inputs, trusted: request.trusted, checkout: request.checkout},
      compose,
    )
    result(fields)
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error)
    const [summary = message] = message.split('\n', 1)
    if (summary !== message) process.stderr.write(`${message}\n`)
    fail(summary)
  }
}
