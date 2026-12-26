// Publishing the extractor's one document, the extraction or a failure report (.decisions/0070-extractor-result-file.md):
// to the file the request names in `result`, written beside it and renamed to it once, so nothing else the process
// prints can mix with it; else to stdout, as the runner reads it from an extractor that doesn't publish one.
import {closeSync, fchmodSync, openSync, renameSync} from 'node:fs'
import {isAbsolute} from 'node:path'
import {RESULT_FILE_MODE} from './constants.ts'
import {shared} from './shared.ts'
import {writeAll} from './stdout.ts'

/** Where the runner asked for the document: its request's `result`, when it is one the SDK can publish to. */
export function publishTo(result: unknown): void {
  if (typeof result !== 'object' || result === null) return
  const {file, maxBytes} = result as {file?: unknown; maxBytes?: unknown}
  if (typeof file !== 'string' || !isAbsolute(file)) return
  if (typeof maxBytes !== 'number' || !Number.isSafeInteger(maxBytes) || maxBytes < 1) return
  shared.result = {file, maxBytes}
}

/** How large `text` is, and the most the runner reads, when it asked for the document in a file and it is larger. */
export function overBound(text: string): {bytes: number; maxBytes: number} | undefined {
  const maxBytes = shared.result?.maxBytes
  const bytes = Buffer.byteLength(text, 'utf8')
  return maxBytes !== undefined && bytes > maxBytes ? {bytes, maxBytes} : undefined
}

/**
 * Publishes `text`, the extractor's one document: whole, before it returns, as the process may exit next. In a file,
 * it is written to `<file>.tmp`, which must not exist, closed, then renamed to the file the runner reads.
 */
export function publish(text: string): void {
  const target = shared.result
  if (target === undefined) {
    writeAll(1, text)
    return
  }
  const temporary = `${target.file}.tmp`
  const fd = openSync(temporary, 'wx', RESULT_FILE_MODE)
  try {
    // Its mode as said, whatever the umask took from it.
    fchmodSync(fd, RESULT_FILE_MODE)
    writeAll(fd, text)
  } finally {
    closeSync(fd)
  }
  renameSync(temporary, target.file)
}
