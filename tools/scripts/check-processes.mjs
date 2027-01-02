// Rule `processes/chokepoint`: the CLI starts its programs through one recorded place, so a run lists what the CLI
// started (`--verbose`, and a failed extraction's log). The list is an audit trail of the CLI's own code, not a
// guarantee: what those programs start in turn is invisible to it. For Rust, Clippy is the check on the real syntax tree
// (`disallowed-methods` in each covered crate's clippy.toml, which this makes sure stay there); this also flags a process
// start in code only another OS compiles, which Clippy in CI doesn't read, skipping code compiled only for tests as the
// CI guards read Rust (tools/cli/src/lib/ci-rust-extent.ts). Later languages add their own entry to `languages`.
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {closing} from '../cli/src/lib/ci-rust-brackets.ts'
import {itemOnlyEnd} from '../cli/src/lib/ci-rust-extent.ts'
import {cfgAttributes} from '../cli/src/lib/ci-rust-attributes.ts'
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

/** A `#[path = "…"]` attribute, and the file it names. */
const pathAttribute = /#\[\s*path\s*=\s*"([^"]*)"\s*\]/u

/** An out-of-line module declaration, in code alone: `mod worker;`, `pub(crate) mod worker;`. */
const moduleDeclaration = /\bmod\s+\w+\s*;/u

/**
 * Whether the Rust source `text` declares a module from the file `file`, in its directory, with `#[path = "file"]`
 * only for tests: every `mod …;` such an attribute belongs to is there, as code, but not once its test-only items are
 * stripped ([`rustWithoutTests`]), whichever order its attributes are in; `undefined` when no `#[path]` in it names
 * that file.
 */
function pathDeclaredForTests(text, file) {
  const lines = text.split('\n')
  const code = codeOnly(text).split('\n')
  const kept = rustWithoutTests(text).split('\n')
  const declarations = lines.flatMap((line, index) => {
    if (pathAttribute.exec(line)?.[1] !== file || !code[index].includes('#[')) return []
    const declaration = code.findIndex((later, at) => at >= index && moduleDeclaration.test(later))
    if (declaration === -1) return []
    return [declaration]
  })
  if (declarations.length === 0) return undefined
  return declarations.every(index => kept[index].trim() === '')
}

/**
 * Whether the Rust file `path` is compiled only for tests, reading the files it names with `source` (its text, or
 * `undefined`) and looking for `#[path]` declarations among `files` beside it. It must be named as one
 * ([`rustTestFile`]), and every declaration found must be test-only: behind a test-only attribute, or in a module
 * compiled only for tests. That covers its parent module's `mod name;`, and a `#[path = "name.rs"]` in a file beside
 * it. A file named as one that nothing is found to declare is read, as is one that a parent declares for every build
 * (`rules_api/rule_tests.rs`) or that a `#[path]` compiles in (`#[cfg(windows)] #[path = "worker_tests.rs"] mod worker;`).
 */
export function rustTestOnly(path, source, files = []) {
  if (!rustTestFile(path)) return false
  const {name, parents} = rustModule(path)
  const found = []
  for (const parent of parents) {
    const text = source(parent)
    const declared = text === undefined ? undefined : declaredForTests(text, name)
    if (declared !== undefined) found.push(declared || rustTestOnly(parent, source, files))
  }
  const directory = path.slice(0, path.lastIndexOf('/') + 1)
  const file = path.slice(directory.length)
  for (const sibling of files) {
    if (sibling === path || !sibling.startsWith(directory) || sibling.slice(directory.length).includes('/')) continue
    const text = sibling.endsWith('.rs') ? source(sibling) : undefined
    const declared = text === undefined ? undefined : pathDeclaredForTests(text, file)
    if (declared !== undefined) found.push(declared || rustTestOnly(sibling, source, files))
  }
  return found.length > 0 && found.every(Boolean)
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
    // Clippy reads the real syntax tree: every crate the chokepoint covers disallows these outside it, and this keeps
    // the list from shrinking. The scan above also reads code only another OS compiles, which Clippy in CI doesn't.
    clippy: ['packages/cli/clippy.toml'],
    disallowed: ['std::process::Command::new', 'tokio::process::Command::new'],
    starts: /\bCommand\s*::\s*new\s*\(/gu,
    withoutTests: rustWithoutTests,
    advice:
      "Start a process with crate::runtime::launch (packages/cli/src/runtime/process/launch.rs), which records it for --verbose and the run's log",
  },
]

/** A `cfg` attribute's condition, from its `(` to its `)`, that compiles what it applies to only for tests. */
const testCondition = /^\(\s*(?:test|all\(\s*test\b[\s\S]*\))\s*\)$/u

/** The text of `lines` from `open` to `close`, both included. */
function between(lines, open, close) {
  if (open.line === close.line) return lines[open.line].slice(open.column, close.column + 1)
  const middle = lines.slice(open.line + 1, close.line)
  return [lines[open.line].slice(open.column), ...middle, lines[close.line].slice(0, close.column + 1)].join('\n')
}

/**
 * `text` with every Rust item compiled only for tests (`#[cfg(test)]` or `#[cfg(all(test, …))]` before it, or an inner
 * `#![cfg(test)]` in it) blanked, line for line, so findings keep their line numbers. Where each item ends, its `;` or
 * its block, is the CI guards' reading of Rust (tools/cli/src/lib/ci-rust-extent.ts). A test-only statement, match arm
 * or field is kept and checked.
 */
export function rustWithoutTests(text) {
  const lines = text.split('\n')
  const kept = [...lines]
  let covered = -1
  // Read as code: an attribute in a comment or a string compiles nothing out.
  for (const {line, open, inner, scope} of cfgAttributes(lines)) {
    if (line <= covered) continue
    const close = closing(lines, open, '(', ')')
    if (!testCondition.test(between(lines, open, close))) continue
    // An inner attribute (`#![cfg(test)]`) compiles the block it's in only for tests, or at the file's level, the file.
    if (inner && !scope) return lines.map(whole => ' '.repeat(whole.length)).join('\n')
    // An outer attribute leaves out only the item it applies to: on a statement, match arm or field, where an
    // expression's end can't always be told without a parser, the code stays and is checked, so a misread end can never
    // hide production code; so does an item whose end can't be told. Such a start in test-only code belongs in a test
    // item.
    const end = scope?.end ?? itemOnlyEnd(lines, {line: close.line, column: close.column + 1})
    if (end === undefined) continue
    blank(kept, scope?.start ?? {line, column: lines[line].search(/\S/u)}, end)
    covered = end.line
  }
  return kept.join('\n')
}

/** Blanks `kept` from `from` to `to`, both included, keeping every other character: code after the item on its last line stays. */
function blank(kept, from, to) {
  for (let line = from.line; line <= to.line; line++) {
    const text = kept[line]
    const start = line === from.line ? from.column : 0
    const stop = line === to.line ? to.column + 1 : text.length
    kept[line] = text.slice(0, start) + ' '.repeat(Math.max(0, stop - start)) + text.slice(stop)
  }
}

/** The TOML `text` with its comments removed: from a `#` outside a string to the end of its line. */
function withoutTomlComments(text) {
  return text
    .split('\n')
    .map(line => {
      let quoted = false
      for (let index = 0; index < line.length; index++) {
        if (quoted && line[index] === '\\') index++
        else if (line[index] === '"') quoted = !quoted
        else if (line[index] === '#' && !quoted) return line.slice(0, index)
      }
      return line
    })
    .join('\n')
}

/**
 * The methods of `disallowed` (paths of words and `::`, nothing a pattern reads specially) that the Clippy configuration
 * `text` doesn't disallow: every one, unless an active entry of its `disallowed-methods` array names it, a commented-out
 * one aside.
 */
export function undisallowed(text, disallowed) {
  const active = withoutTomlComments(text)
  const start = /^\s*disallowed-methods\s*=\s*\[/mu.exec(active)
  if (!start) return [...disallowed]
  // The array runs to its `]`, past the brackets any of its strings hold.
  let end = start.index + start[0].length
  for (let depth = 1, quoted = false; end < active.length && depth > 0; end++) {
    const character = active[end]
    if (quoted && character === '\\') end++
    else if (character === '"') quoted = !quoted
    else if (!quoted && character === '[') depth++
    else if (!quoted && character === ']') depth--
  }
  const entries = active.slice(start.index, end)
  return disallowed.filter(method => !new RegExp(String.raw`\{\s*path\s*=\s*"${method}"`, 'u').test(entries))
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
    const paths = tracked.filter(path => language.read(path) && path !== language.chokepoint && !language.testOnly(path, source, tracked))
    for (const path of paths) {
      const text = source(path)
      if (text === undefined) continue
      for (const line of findings(text, language)) problems.push(`${path}:${line}: ${rule}: ${language.advice}`)
    }
    for (const config of language.clippy ?? []) {
      const text = source(config) ?? ''
      for (const method of undisallowed(text, language.disallowed)) {
        problems.push(`${config}: ${rule}: disallow ${method} (disallowed-methods), so Clippy keeps it to the chokepoint`)
      }
    }
    counts.push(`${paths.length} ${language.name} sources`)
  }
  if (problems.length) throw new Error(`Process starts outside their language's chokepoint:\n${problems.join('\n')}`)
  console.log(`Processes: every start goes through its chokepoint in ${counts.join(', ')}`)
}
