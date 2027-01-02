// Rule `processes/chokepoint`: the CLI starts its programs through one recorded place, so a run lists what the CLI
// started (`--verbose`, and a failed extraction's log). The list is an audit trail of the CLI's own code, not a
// guarantee: what those programs start in turn is invisible to it. This flags a process start anywhere else in the code
// each language's entry reads, tests aside; later languages add their own entry to `languages`. Rust is also checked by
// Clippy (`disallowed-methods` in packages/cli/clippy.toml); this fails before a build does.
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {codeOnly} from './check-network.mjs'

export const rule = 'processes/chokepoint'

/** Whether `path` (relative to the root, '/'-separated) is named as a Rust file of tests, by its name or its directory. */
export function rustTestFile(path) {
  return /(?:^|\/)(?:tests|test_support|[\w-]+_tests)\.rs$/u.test(path) || /\/tests\//u.test(path)
}

/** The module the Rust file `path` holds, and the files that may declare it with `mod`, nearest first. */
function rustModule(path) {
  const parts = path.split('/')
  const file = parts.pop()
  const name = file === 'mod.rs' ? parts.pop() : file.slice(0, -'.rs'.length)
  const directory = parts.join('/')
  return {name, parents: [`${directory}.rs`, `${directory}/mod.rs`, `${directory}/lib.rs`, `${directory}/main.rs`]}
}

/**
 * Whether the Rust source `text` declares `mod name;` only for tests: the declaration is there, but not once its
 * test-only items are stripped ([`rustWithoutTests`]); `undefined` when it declares no such module.
 */
function declaredForTests(text, name) {
  const declaration = new RegExp(String.raw`^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+${name}\s*;`, 'u')
  const declares = source =>
    codeOnly(source)
      .split('\n')
      .some(line => declaration.test(line))
  if (!declares(text)) return undefined
  return !declares(rustWithoutTests(text))
}

/**
 * Whether the Rust file `path` is compiled only for tests, reading the files it names with `source` (its text, or
 * `undefined`): named as one ([`rustTestFile`]) and declared by its parent module behind a test-only attribute, or in a
 * parent compiled only for tests. A file named as one that no parent declares (one a `#[path]` names) counts as one; a
 * file named as one that a parent declares for every build (`rules_api/rule_tests.rs`) doesn't.
 */
export function rustTestOnly(path, source) {
  if (!rustTestFile(path)) return false
  const {name, parents} = rustModule(path)
  for (const parent of parents) {
    const text = source(parent)
    const declared = text === undefined ? undefined : declaredForTests(text, name)
    if (declared !== undefined) return declared || rustTestOnly(parent, source)
  }
  return true
}

/**
 * The languages checked: the files each reads (`read`), those of them compiled only for tests (`testOnly`, given a way
 * to read another file), the one file per language that may start a process (`chokepoint`), what starts one there (`starts`, matched against code with its strings and comments blanked) and what
 * to do instead (`advice`).
 */
export const languages = [
  {
    name: 'Rust',
    chokepoint: 'packages/cli/src/runtime/process/launch.rs',
    read: path => path.startsWith('packages/cli/src/') && path.endsWith('.rs'),
    testOnly: rustTestOnly,
    starts: /\bCommand\s*::\s*new\s*\(/gu,
    withoutTests: rustWithoutTests,
    advice:
      "Start a process with crate::runtime::launch (packages/cli/src/runtime/process/launch.rs), which records it for --verbose and the run's log",
  },
]

/** Whether `line`, code alone, is an attribute that compiles what follows only for tests: `#[cfg(test)]` or `#[cfg(all(test, …))]`. */
function testOnly(line) {
  return /^#\[cfg\((?:test|all\(\s*test\b.*\))\)\]$/u.test(line.trim())
}

/** The brackets an item nests in, by their opening character: `<` is one only where [`angled`] says so. */
const CLOSING = {'(': ')', '[': ']', '{': '}'}

/**
 * Whether a `<` or `>` in `scan`'s item is a generic's bracket: in its signature, fields and types, but not in a body or
 * past the `=` of a `const`, `static` or `type`, where it is an operator.
 */
function angled(scan) {
  return !scan.expression && !scan.open.includes('{')
}

/** Reads a closing bracket in `scan`'s item: `outside` for one of the scope the item is in, `end` for its body's. */
function close(scan, character) {
  while (scan.open.at(-1) === '<') scan.open.pop()
  if (scan.open.length === 0) return 'outside'
  scan.open.pop()
  // A body's brace ends the item; past the `=` of a `static` or `const`, a block is part of its value, which ends at `;`.
  if (character === '}' && scan.open.length === 0 && !scan.expression) return 'end'
  return undefined
}

/** Reads `text[at]`, code alone, in the item `scan` reads: `end` when the item ends there, `outside` past it. */
function step(scan, text, at) {
  const character = text[at]
  const before = text[at - 1] ?? ' '
  if (character in CLOSING || (character === '<' && angled(scan))) {
    scan.open.push(character)
  } else if (character === '>' && angled(scan) && before !== '-' && before !== '=' && scan.open.at(-1) === '<') {
    scan.open.pop()
  } else if (')]}'.includes(character)) {
    return close(scan, character)
  } else if (scan.open.length > 0) {
    return undefined
  } else if (character === ';' || (character === ',' && !scan.where)) {
    return 'end'
  } else if (character === '=' && !'=<>!'.includes(before) && !'=>'.includes(text[at + 1] ?? ' ')) {
    scan.expression = true
  } else if (!/\w/u.test(before) && /^where\b/u.test(text.slice(at))) {
    scan.where = true
  }
  return undefined
}

/**
 * The line an item starting on line `start` of `code` (code alone, one string a line) ends on, its attributes and
 * brackets (`()`, `[]`, `{}` and a signature's `<>`) nested: the `}` that closes its body, or its first `;` or `,` outside
 * them (`mod tests;`, a `use` or `const`, a field or a variant), a `where` clause's commas aside; the last line when none
 * comes. It never reaches past the scope it is in: a closing bracket of that scope ends it before that bracket's line,
 * or on it when the item has code there.
 */
function itemEnd(code, start) {
  const scan = {open: [], expression: false, where: false}
  for (let line = start; line < code.length; line++) {
    const text = code[line]
    for (let at = 0; at < text.length; at++) {
      const read = step(scan, text, at)
      if (read === 'end') return line
      if (read === 'outside') return text.slice(0, at).trim() ? line : Math.max(start, line - 1)
    }
  }
  return code.length - 1
}

/**
 * `text` with every item compiled only for tests (`#[cfg(test)]` or `#[cfg(all(test, …))]` before a module, function,
 * `impl` or any other item) blanked, line for line, so findings keep their line numbers.
 */
export function rustWithoutTests(text) {
  const lines = text.split('\n')
  const code = codeOnly(text).split('\n')
  for (let index = 0; index < lines.length; index++) {
    if (!testOnly(code[index])) continue
    const end = itemEnd(code, index + 1)
    for (let blank = index; blank <= Math.min(end, lines.length - 1); blank++) lines[blank] = ''
    index = end
  }
  return lines.join('\n')
}

/** The 1-based lines in `text`, a file `language` reads, that start a process. */
export function findings(text, language) {
  const kept = codeOnly(language.withoutTests(text))
  return [...kept.matchAll(language.starts)].map(match => kept.slice(0, match.index).split('\n').length)
}

/** The text of the file at `path` under `root`, or `undefined` when there's none (a tracked file deleted in the working tree). */
function sourceIn(root, path) {
  try {
    return readFileSync(join(root, path), 'utf8')
  } catch (error) {
    if (error.code !== 'ENOENT' && error.code !== 'ENOTDIR') throw error
    return undefined
  }
}

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const tracked = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
    .split('\0')
    .filter(Boolean)
  const source = path => sourceIn(root, path)
  const problems = []
  const counts = []
  for (const language of languages) {
    const paths = tracked.filter(path => language.read(path) && path !== language.chokepoint && !language.testOnly(path, source))
    for (const path of paths) {
      const text = source(path)
      if (text === undefined) continue
      for (const line of findings(text, language)) problems.push(`${path}:${line}: ${rule}: ${language.advice}`)
    }
    counts.push(`${paths.length} ${language.name} sources`)
  }
  if (problems.length) throw new Error(`Process starts outside their language's chokepoint:\n${problems.join('\n')}`)
  console.log(`Processes: every start goes through its chokepoint in ${counts.join(', ')}`)
}
