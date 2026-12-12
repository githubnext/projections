// node:test's failures in a run's output: the TAP reporter's `not ok` blocks and the spec reporter's summary, each
// with where the assertion failed (problems.ts reads the rest of a run's output).
import {nodeTestBlockReach, specReporterBlockReach} from '../constants.ts'

/** A failed test: the file and line where it failed, and its name and error. */
export interface NodeTestFailure {
  path: string
  /** Whether `path` is relative to the directory the run printed (a test's own location), not absolute (a frame). */
  fromDirectory: boolean
  line: number
  message: string
}

/** Text that YAML may have quoted in single quotes, without them. */
const unquoted = (text: string) => text.replace(/^'/u, '').replace(/'$/u, '')

/** The failure a node:test report starts at `lines[index]`, if one does. */
export function nodeTestFailure(lines: readonly string[], index: number): NodeTestFailure | undefined {
  return tapFailure(lines, index) ?? specFailure(lines, index)
}

/** `not ok N - name` with a YAML block holding `location: 'path:line:col'` and `error: '...'`. */
function tapFailure(lines: readonly string[], index: number): NodeTestFailure | undefined {
  const name = /^\s*not ok \d+ - (.+)$/u.exec(lines[index] ?? '')?.[1]
  if (name === undefined || /^\s*#/u.test(name)) return undefined
  const block = lines.slice(index + 1, index + nodeTestBlockReach)
  const end = block.findIndex(next => /^\s*(?:not )?ok \d+ /u.test(next))
  const body = end >= 0 ? block.slice(0, end) : block
  const [, path, line] = body.map(next => /location: '(.+?):(\d+):\d+'/u.exec(next)).find(Boolean) ?? []
  if (path === undefined) return undefined
  const error = body.map(next => /^\s+error: [|>]?-?(.*)$/u.exec(next)?.[1]).find(text => text !== undefined)
  const errorText =
    (error === undefined ? '' : unquoted(error.trimStart())) ||
    (body.find((next, at) => at > 0 && /^\s+error:/u.test(body[at - 1] ?? ''))?.trim() ?? '') ||
    'failed'
  return {path, fromDirectory: false, line: Number(line), message: `${name}: ${errorText}`}
}

/**
 * The spec reporter's summary: `test at path:line:col`, `✖ name (12ms)`, the error, then its stack, whose first frame
 * outside Node is where the assertion failed.
 */
function specFailure(lines: readonly string[], index: number): NodeTestFailure | undefined {
  const [, path, line] = /^test at (.+?):(\d+):\d+$/u.exec(lines[index] ?? '') ?? []
  const failed = lines[index + 1] ?? ''
  if (path === undefined || !failed.startsWith('✖ ')) return undefined
  const name = failed.replace(/^✖ /u, '').replace(/ \([\d.]+m?s\)$/u, '')
  const block = lines.slice(index + 2, index + specReporterBlockReach)
  const end = block.findIndex(next => next.startsWith('test at ') || next.startsWith('ℹ '))
  const body = end >= 0 ? block.slice(0, end) : block
  const error =
    body
      .find(next => next.trim() !== '' && !/^\s+at /u.test(next))
      ?.trim()
      .replace(/^\w*Error \[\w+\]: /u, '') ?? 'failed'
  const [, framed, frameLine] =
    body.map(next => (/^\s+at /u.test(next) ? /(?:file:\/\/)?(\/[^():]+):(\d+):\d+\)?$/u.exec(next) : null)).find(Boolean) ?? []
  const message = `${name}: ${error}`
  return framed === undefined
    ? {path, fromDirectory: true, line: Number(line), message}
    : {path: framed, fromDirectory: false, line: Number(frameLine), message}
}
