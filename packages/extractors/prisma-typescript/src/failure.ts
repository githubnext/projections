// The package's failures, as it reports them: a summary in its own words of what went wrong and what to do, and the
// error itself as the first error, located where it is known (.decisions/0034-failure-summaries-are-the-sdks-words.md).
import type {Diagnostic} from '@githubnext/projections-sdk/extractor'

/** Where `first` is, as `path:line` (or `path` alone), or `undefined` when it names no file. */
function where(first: Diagnostic): string | undefined {
  if (first.path === undefined) return undefined
  else if (first.line === undefined) return first.path
  else return `${first.path}:${first.line}`
}

/** A failure the package understood: its summary, and the first error, located where it is known. */
export class PrismaFailure extends Error {
  /** What went wrong and what to do, in the package's own words. */
  readonly summary: string
  /** The first error, located where it is known. */
  readonly first: Diagnostic | undefined

  constructor(summary: string, first?: Diagnostic, options?: ErrorOptions) {
    const stop = /[.!?:]$/u.test(summary) ? '' : '.'
    const at = first && where(first)
    const located = at === undefined ? first?.message : `${at}: ${first?.message ?? ''}`
    super(located === undefined ? summary : `${summary}${stop} First: ${located}`, options)
    this.name = 'PrismaFailure'
    this.summary = summary
    this.first = first
  }
}

/** The failure `error` is, or one of its causes is, when the package reported one. */
export function prismaFailure(error: unknown): PrismaFailure | undefined {
  const seen = new Set<unknown>()
  for (let cause = error; cause instanceof Error && !seen.has(cause); cause = cause.cause) {
    if (cause instanceof PrismaFailure) return cause
    seen.add(cause)
  }
  return undefined
}
