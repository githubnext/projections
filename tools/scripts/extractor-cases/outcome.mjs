// What an end-to-end case's run gave, made machine-independent, and how it is checked against (or written as) the files
// the case expects: each side's extraction, or its failure, and its warnings, and a comparison case's comparison.
import {spawnSync} from 'node:child_process'
import {existsSync, mkdtempSync, readFileSync, rmSync, unlinkSync, writeFileSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join, parse, relative} from 'node:path'

/** The CLI's message for a warning an extractor reported, among the saved extraction's limitation entries. */
const WARNED_ID = 'cli.extractor-warned'

/** How many lines of a difference a failing case prints. */
const DIFF_LINES = 80

/** The file contents of `value`: indented JSON, as every expected file is written. */
export const rendered = value => `${JSON.stringify(value, null, 2)}\n`

/** A character of a path's name, or a separator, which a whole path neither follows nor (but for a separator) precedes. */
const NAME_CHARACTER = String.raw`[\w.~-]`

/** What a regular expression reads as syntax rather than as itself. */
const SYNTAX = /[$()*+.?[\\\]^{|}]/gu

/** `path` where it is a whole path, or starts one: not inside a longer name, and followed by a separator or no name. */
const wholePath = path =>
  new RegExp(String.raw`(?<!${NAME_CHARACTER}|[/\\])${path.replaceAll(SYNTAX, String.raw`\$&`)}(?!${NAME_CHARACTER})`, 'gu')

/**
 * `value` with each of `places`' paths (`[[path, placeholder]]`, longest first) written as its placeholder where it is
 * a whole path, so what names the scratch repository or the home directory is the same on every machine. A place that
 * is a file system's root names no particular machine and is left out.
 */
export function portable(value, places) {
  const patterns = places.filter(([path]) => parse(path).root !== path).map(([path, placeholder]) => [wholePath(path), placeholder])
  const rewrite = item => {
    if (typeof item === 'string') return patterns.reduce((text, [pattern, placeholder]) => text.replaceAll(pattern, placeholder), item)
    if (Array.isArray(item)) return item.map(rewrite)
    if (typeof item === 'object' && item !== null) {
      return Object.fromEntries(Object.entries(item).map(([key, each]) => [key, rewrite(each)]))
    }
    return item
  }
  return rewrite(value)
}

/** The warnings an extraction document's limitations record, as the extractor reported them: its entries' words. */
export function warningsOf(document) {
  return (document?.provenance?.limitationEntries ?? [])
    .flatMap(entry => (Array.isArray(entry?.words) ? entry.words : []))
    .filter(word => word?.id === WARNED_ID && typeof word.args?.warning === 'string')
    .map(word => word.args.warning)
}

/** Where an error is, as the extractor SDKs say it: `path:line:column`, `path:line` or `path`; empty without a path. */
function located({path, line, column}) {
  if (path === undefined) return ''
  else if (line === undefined) return path
  else if (column === undefined) return `${path}:${line}`
  else return `${path}:${line}:${column}`
}

/**
 * The CLI's error report as a case expects it: its code and, when the extractor reported its failure, its summary and
 * first error (the report's `failure`), as the SDKs word that error: where, its code, then its message. Never read from
 * the report's `message`, which words them for a person (decision 0234).
 */
export function failureOf(report) {
  const {code, failure} = report?.error ?? {}
  if (typeof failure?.summary !== 'string') return {code}
  const first = failure.first
  if (!first) return {code, summary: failure.summary}
  const at = [located(first), first.code].filter(Boolean).join(' ')
  return {code, summary: failure.summary, first: at ? `${at}: ${first.message}` : first.message}
}

/**
 * The files a case's outcome writes, `[{file, text, shared}]`, and those it must not have (`absent`): per side, its
 * extraction or failure and any warnings, then the comparison of two extractions.
 */
export function outcomeFiles(testCase, outcome) {
  const files = []
  const absent = []
  for (const [index, {expected}] of testCase.sides.entries()) {
    const side = outcome.sides[index]
    if (side.failure === undefined) {
      files.push({file: expected.extraction, text: rendered(side.extraction), shared: expected.shared})
      absent.push(expected.failure)
    } else {
      files.push({file: expected.failure, text: rendered(side.failure)})
      if (!expected.shared) absent.push(expected.extraction)
    }
    if (side.warnings?.length) files.push({file: expected.warnings, text: rendered(side.warnings)})
    else absent.push(expected.warnings)
  }
  if (testCase.comparison !== undefined) {
    if (outcome.comparison === undefined) absent.push(testCase.comparison)
    else files.push({file: testCase.comparison, text: rendered(outcome.comparison)})
  }
  return {files, absent}
}

/** How `text` differs from what `file` holds, as `git diff` prints it (at most [`DIFF_LINES`] lines). */
function difference(file, text) {
  const scratch = mkdtempSync(join(tmpdir(), 'projections-case-diff-'))
  try {
    const actual = join(scratch, 'actual')
    writeFileSync(actual, text)
    const diff = spawnSync('git', ['diff', '--no-index', '--no-color', '--unified=3', '--', file, actual], {encoding: 'utf8'})
    const lines = diff.stdout.split('\n').filter(line => !/^(?:diff --git|index |--- |\+\+\+ )/u.test(line))
    const shown = lines.slice(0, DIFF_LINES)
    if (lines.length > DIFF_LINES) shown.push(`… ${lines.length - DIFF_LINES} more lines`)
    return shown.join('\n').trimEnd()
  } finally {
    rmSync(scratch, {recursive: true, force: true})
  }
}

/**
 * Checks `outcome` against the files `testCase` has, byte for byte: a list of `{file, message, diff}` for each that
 * differs, is missing or shouldn't be there. With `bless`, writes the outcome's files and removes those it doesn't
 * have instead, listing each in `written`.
 */
export function judge(root, testCase, outcome, {bless = false} = {}) {
  const {files, absent} = outcomeFiles(testCase, outcome)
  const problems = []
  const written = []
  const shown = file => relative(root, file)
  for (const {file, text} of files) {
    const current = existsSync(file) ? readFileSync(file, 'utf8') : undefined
    if (current === text) continue
    if (bless) {
      writeFileSync(file, text)
      written.push(shown(file))
    } else if (current === undefined) {
      problems.push({file: shown(file), message: 'is missing: bless the case to write it, after checking what it holds'})
    } else {
      problems.push({file: shown(file), message: 'differs from what the run gave', diff: difference(file, text)})
    }
  }
  for (const file of absent.filter(each => existsSync(each))) {
    if (bless) {
      unlinkSync(file)
      written.push(`${shown(file)} (removed)`)
    } else {
      problems.push({file: shown(file), message: 'is there, but the run gave none: bless the case to remove it'})
    }
  }
  return {problems, written}
}
