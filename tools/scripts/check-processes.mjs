// Rule `processes/chokepoint`: the CLI starts its programs through one recorded place, so a run lists what the CLI
// started (`--verbose`, and a failed extraction's log), and the Rust SDK and the Rust built-ins start theirs through one
// of their own, which an extractor reports to the runner. The list is an audit trail of that code, not a guarantee: what
// those programs start in turn is invisible to it. This flags a process start anywhere else in the code each language's
// entry reads, tests aside; later languages add their own entry to `languages`. Rust is also checked by Clippy
// (`disallowed-methods` in packages/cli/clippy.toml and packages/extractors/clippy.toml); this fails before a build
// does.
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {codeOnly} from './check-network.mjs'

export const rule = 'processes/chokepoint'

/** Whether `path` (relative to the root, '/'-separated) is a Rust file of tests alone, by its name or its directory. */
export function rustTestFile(path) {
  return /(?:^|\/)(?:tests|test_support|[\w-]+_tests)\.rs$/u.test(path) || /\/tests\//u.test(path)
}

/** Whether `path` is Rust source of the CLI or of an extractor crate (the Rust SDK and the built-ins written with it). */
function rustSource(path) {
  return (path.startsWith('packages/cli/src/') || /^packages\/extractors\/[^/]+\/src\//u.test(path)) && path.endsWith('.rs')
}

/**
 * The languages checked: the files each reads (`read`), the files that may start a process (`chokepoints`: one for
 * each program of the language, the CLI and the SDK its extractors are written with), what starts one there (`starts`,
 * matched against code with its strings and comments blanked) and what to do instead (`advice`).
 */
export const languages = [
  {
    name: 'Rust',
    chokepoints: ['packages/cli/src/runtime/process/launch.rs', 'packages/extractors/sdk/src/launch.rs'],
    read: path => rustSource(path) && !rustTestFile(path),
    starts: /\bCommand\s*::\s*new\s*\(/gu,
    withoutTests: rustWithoutTests,
    advice:
      "Start a process with crate::runtime::launch in the CLI (packages/cli/src/runtime/process/launch.rs), or with Context::tool in an extractor (projections_extractor_sdk::launch for what it can't run), which records it for --verbose and the run's log",
  },
]

/** Whether `line`, code alone, is an attribute that compiles what follows only for tests: `#[cfg(test)]` or `#[cfg(all(test, …))]`. */
function testOnly(line) {
  return /^#\[cfg\((?:test|all\(\s*test\b.*\))\)\]$/u.test(line.trim())
}

/**
 * The line an item starting on line `start` of `code` (code alone, one string a line) ends on: its first `;` outside
 * braces (`mod tests;`), or the brace that closes its first; the last line when neither comes.
 */
function itemEnd(code, start) {
  let depth = 0
  let opened = false
  for (let line = start; line < code.length; line++) {
    for (const character of code[line]) {
      if (character === '{') {
        depth++
        opened = true
      } else if (character === '}') {
        depth--
        if (opened && depth === 0) return line
      } else if (character === ';' && depth === 0) return line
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
    let start = index + 1
    while (start < lines.length && code[start].trim().startsWith('#[')) start++
    const end = itemEnd(code, start)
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

if (import.meta.main) {
  const root = fileURLToPath(new URL('../../', import.meta.url))
  const tracked = execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
    .split('\0')
    .filter(Boolean)
  const problems = []
  const counts = []
  for (const language of languages) {
    const paths = tracked.filter(path => language.read(path) && !language.chokepoints.includes(path))
    for (const path of paths) {
      let text
      try {
        text = readFileSync(join(root, path), 'utf8')
      } catch (error) {
        // A tracked file deleted in the working tree.
        if (error.code !== 'ENOENT') throw error
        continue
      }
      for (const line of findings(text, language)) problems.push(`${path}:${line}: ${rule}: ${language.advice}`)
    }
    counts.push(`${paths.length} ${language.name} sources`)
  }
  if (problems.length) throw new Error(`Process starts outside their language's chokepoint:\n${problems.join('\n')}`)
  console.log(`Processes: every start goes through its chokepoint in ${counts.join(', ')}`)
}
