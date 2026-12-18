// The Prisma 5–7 reader as an extractor process: what runs it, or a team's extension built on it, under Projections'
// custom extractor protocol.
import {fail, readRequest, result} from '@githubnext/projections-sdk/extractor'
import type {Passes} from '@githubnext/projections-sdk/decomposition'
import {extractSchema, schemaDefaults} from './passes.ts'
import type {SchemaAnalysis} from './read.ts'

/**
 * Run a build of the Prisma 5–7 reader as an extractor process: read the request on stdin, read the revision's schema
 * with the project's own Prisma, and write the extraction to stdout. A failure exits nonzero, its first line on
 * stdout's failure report and all of it on stderr. `compose` returns the passes; by default, the reader's.
 */
export async function mainSchema(compose: () => Passes<SchemaAnalysis> = schemaDefaults): Promise<void> {
  try {
    const request = readRequest()
    const {protocolVersion: _version, ...fields} = await extractSchema(
      {root: request.root, files: request.files(), inputs: request.inputs, checkout: request.checkout},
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
