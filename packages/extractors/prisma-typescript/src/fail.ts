// How an extractor process built on the package ends when it fails: a failure the package understood with its summary
// and first error, any other with its message's first line, and the whole message on stderr.
import {fail} from '@githubnext/projections-sdk/extractor'
import {prismaFailure} from './failure.ts'

/** End the process for `error`. */
export function failWith(error: unknown): never {
  const message = error instanceof Error ? error.message : String(error)
  const understood = prismaFailure(error)
  if (understood) {
    process.stderr.write(`${message}\n`)
    fail(understood.summary, understood.first)
  }
  const [summary = message] = message.split('\n', 1)
  if (summary !== message) process.stderr.write(`${message}\n`)
  return fail(summary)
}
