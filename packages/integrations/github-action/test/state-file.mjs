// How the fake APIs (fake-github.mjs, fake-pull-request-api.mjs), run as servers for the end-to-end check, write what
// they hold for the next step to read.
import {renameSync, writeFileSync} from 'node:fs'

/**
 * Replaces `file` with `value` as JSON, atomically: written beside it, then renamed over it, so a reader sees either
 * the whole previous state or the whole new one, never a truncated file.
 */
export function writeState(file, value) {
  const written = `${file}.${process.pid}.tmp`
  writeFileSync(written, JSON.stringify(value))
  renameSync(written, file)
}
