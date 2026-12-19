// How the conformance runner (../sdk-conformance.mjs) readies a case for a driver: what its family needs on disk (a
// revision) under a fresh temporary directory, with the paths the case names filled in.
import {mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join} from 'node:path'

/** `value` with every string that is `from`, or a path under it, moved under `to`. */
function moved(value, from, to) {
  if (typeof value === 'string') return value === from || value.startsWith(`${from}/`) ? `${to}${value.slice(from.length)}` : value
  if (Array.isArray(value)) return value.map(item => moved(item, from, to))
  if (value && typeof value === 'object') {
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, moved(item, from, to)]))
  }
  return value
}

/** A fresh, real temporary directory: what the case's paths are under, and its cleanup. */
function temporary() {
  const directory = realpathSync(mkdtempSync(join(tmpdir(), 'projections-conformance-')))
  return {directory, cleanup: () => rmSync(directory, {recursive: true, force: true})}
}

/** Writes each of `names`, empty, under `directory`. */
function written(directory, names = []) {
  for (const name of names) {
    mkdirSync(join(directory, name, '..'), {recursive: true})
    writeFileSync(join(directory, name), '')
  }
}

/**
 * A protocol case ready for a driver: its revision, a fresh directory holding its `files`, in place of the root its
 * request names, in the request and in what it expects, so an SDK that opens the revision when it reads the request
 * opens a real one.
 */
function preparedProtocol(testCase) {
  const {directory, cleanup} = temporary()
  written(directory, testCase.files)
  const named = testCase.stdin.repository.root
  const stdin =
    named === undefined
      ? testCase.stdin
      : {...testCase.stdin, repository: {...moved(testCase.stdin.repository, named, directory), root: directory}}
  const outcomes = Object.fromEntries(['expected', 'report'].filter(key => testCase[key] !== undefined).map(key => [key, testCase[key]]))
  const expected = named === undefined ? outcomes : moved(outcomes, named, directory)
  return {testCase: {...testCase, stdin, ...expected}, cleanup}
}

/** A failures case ready for a driver: a request for a fresh, empty revision, for its extractor to read on stdin. */
function preparedFailures(testCase) {
  const {directory, cleanup} = temporary()
  const stdin = {
    protocolVersion: 0,
    projection: {id: 'conformance', definition: {id: 'conformance'}},
    repository: {
      mode: 'materialized',
      root: directory,
      revision: {kind: 'commit', ref: 'HEAD', commit: '0123456789abcdef0123456789abcdef01234567', dirty: false},
    },
    capabilities: {trusted: true, network: false},
  }
  return {testCase: {...testCase, stdin}, cleanup}
}

/** A case ready for a driver: with what its family needs on disk, and how to remove it. */
export function prepared(family, testCase) {
  if (family === 'protocol' && testCase.stdin?.repository) return preparedProtocol(testCase)
  if (family === 'failures') return preparedFailures(testCase)
  return {testCase}
}
