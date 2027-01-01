// Rule `processes/chokepoint`: Projections' own code starts programs only through one place per language, so a run
// lists what our code started. The CLI starts its programs through `runtime::launch`, which `--verbose` and a failed
// extraction's log list; each SDK (and the built-ins written with it, and the Node and Python helpers) through its own,
// which an extractor reports to the runner; and the local hosts (the VS Code extension, the Copilot canvas, the GitHub
// Action's scripts) and the engine's and comparator runtime's Node bindings through one module each, which records
// what it started (the extension's output channel, the canvas's standard error, the Action's log). The list is an audit
// trail of our own code, not a guarantee and not a boundary: programs those programs start, and third-party extensions
// and libraries that start processes internally, are invisible to it.
//
// This flags a process start anywhere else in the repository's files of each language in `languages`, leaving out only
// that language's tests and the paths in check-processes/exemptions.mjs (tools/, build scripts, fixtures, conformance
// drivers and the rest, each with why), so shipped code is covered wherever it is added. Rust is also checked by Clippy
// (`disallowed-methods` in packages/cli/clippy.toml and packages/extractors/clippy.toml), and the TypeScript sources
// by ESLint (`no-restricted-imports`); this fails before a build does.
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {codeOnly} from './check-network.mjs'
import {blanked, cFamilyLanguages} from './check-processes/c-family.mjs'
import {exempt, exemptions} from './check-processes/exemptions.mjs'
import {rubyPhpElixirSwiftLanguages} from './check-processes/ruby-php-elixir-swift.mjs'

export const rule = 'processes/chokepoint'
export {exemptions} from './check-processes/exemptions.mjs'
export {csharpTestFile, goTestFile, javaTestFile} from './check-processes/c-family.mjs'
export {elixirTestFile, phpTestFile, rubyTestFile, swiftTestFile} from './check-processes/ruby-php-elixir-swift.mjs'

/** Whether `path` (relative to the root, '/'-separated) is a Rust file of tests alone, by its name or its directory. */
export function rustTestFile(path) {
  return /(?:^|\/)(?:tests|test_support|[\w-]+_tests)\.rs$/u.test(path) || /\/tests\//u.test(path)
}

/** Whether `path` is Rust source the check reads: any in the repository, the exemptions aside. */
function rustSource(path) {
  return path.endsWith('.rs') && !exempt(path)
}

/** Whether `path` is a TypeScript or JavaScript file of tests alone, by its name or its directory. */
export function scriptTestFile(path) {
  return /\.(?:test|spec)\.[cm]?[jt]sx?$/u.test(path) || /(?:^|\/)(?:test|tests|browser)\//u.test(path)
}

/** Whether `path` is TypeScript or JavaScript source the check reads: any in the repository, the exemptions aside. */
function scriptSource(path) {
  return /\.[cm]?[jt]sx?$/u.test(path) && !exempt(path)
}

/** Whether `path` is a Python file of tests alone, or of the conformance driver, which starts the extractor it tests. */
export function pythonTestFile(path) {
  return /(?:^|\/)(?:test_[^/]*|[^/]*_test|conftest)\.py$/u.test(path) || /(?:^|\/)(?:tests|conformance)\//u.test(path)
}

/** Whether `path` is Python source the check reads: any in the repository, the exemptions (vendored code too) aside. */
function pythonSource(path) {
  return path.endsWith('.py') && !exempt(path)
}

/** The characters after which a `/` in JavaScript starts a regular expression rather than dividing. */
const BEFORE_REGEX = new Set('(,=:[!&|?{};+-*%<>~^')

/** The words after which a `/` in JavaScript starts a regular expression rather than dividing. */
const REGEX_AFTER_WORD = /(?:^|[^\w$])(?:return|typeof|instanceof|in|of|new|delete|void|throw|case|do|else|yield|await)$/u

/**
 * `text`, JavaScript or TypeScript, with its comments blanked and its strings kept (a module is named in one), and its
 * type-only imports blanked, which start nothing.
 */
export function scriptCode(text) {
  const out = [...text]
  let index = 0
  let previous = ''
  while (index < text.length) {
    const character = text[index]
    if (text.startsWith('//', index)) {
      const end = text.indexOf('\n', index)
      blanked(out, index, end === -1 ? text.length : end)
      index = end === -1 ? text.length : end
    } else if (text.startsWith('/*', index)) {
      const end = text.indexOf('*/', index + 2)
      const stop = end === -1 ? text.length : end + 2
      blanked(out, index, stop)
      index = stop
    } else if (character === '"' || character === "'" || character === '\x60') {
      let end = index + 1
      while (end < text.length && text[end] !== character) end += text[end] === '\\' ? 2 : 1
      index = end + 1
      previous = character
    } else if (
      character === '/' &&
      (previous === '' || BEFORE_REGEX.has(previous) || REGEX_AFTER_WORD.test(text.slice(0, index).trimEnd()))
    ) {
      // A regular expression, read past so a `//` or quote in it isn't taken for a comment or a string.
      let end = index + 1
      let inClass = false
      while (end < text.length && text[end] !== '\n' && (inClass || text[end] !== '/')) {
        if (text[end] === '[') inClass = true
        else if (text[end] === ']') inClass = false
        end += text[end] === '\\' ? 2 : 1
      }
      index = end + 1
      previous = '/'
    } else {
      if (!/\s/u.test(character)) previous = /[\w$)\]]/u.test(character) ? 'x' : character
      index++
    }
  }
  return out.join('').replaceAll(/\bimport\s+type\b[^;'"\x60]+?\bfrom\s*(['"])[^'"]*\1/gu, match => match.replaceAll(/[^\n]/gu, ' '))
}

/** `text`, Python, with its comments and the contents of its strings (docstrings too) blanked. */
export function pythonCode(text) {
  const out = [...text]
  let index = 0
  while (index < text.length) {
    const character = text[index]
    if (character === '#') {
      const end = text.indexOf('\n', index)
      blanked(out, index, end === -1 ? text.length : end)
      index = end === -1 ? text.length : end
    } else if (character === '"' || character === "'") {
      const quote = text.startsWith(character.repeat(3), index) ? character.repeat(3) : character
      let end = index + quote.length
      while (end < text.length && !text.startsWith(quote, end) && (quote.length === 3 || text[end] !== '\n')) {
        end += text[end] === '\\' ? 2 : 1
      }
      blanked(out, index + quote.length, Math.min(end, text.length))
      index = end + quote.length
    } else index++
  }
  return out.join('')
}

/**
 * The languages checked: the files each reads (`read`: every file of the language, its tests and the exemptions aside),
 * the files that may start a process (`chokepoints`: one for each program or package of the language that starts any),
 * what starts one there (`starts`, matched against `code`, the file's code as the language's entry reads it) and what
 * to do instead (`advice`).
 */
export const languages = [
  {
    name: 'Rust',
    chokepoints: ['packages/cli/src/runtime/process/launch.rs', 'packages/extractors/sdk/src/launch.rs'],
    read: path => rustSource(path) && !rustTestFile(path),
    starts: /\bCommand\s*::\s*new\s*\(/gu,
    code: text => codeOnly(rustWithoutTests(text)),
    advice:
      "Start a process with crate::runtime::launch in the CLI (packages/cli/src/runtime/process/launch.rs), or with Context::tool in an extractor (projections_extractor_sdk::launch for what it can't run), which records it for --verbose and the run's log",
  },
  {
    name: 'TypeScript and JavaScript',
    chokepoints: [
      // The SDK's, and the Node helper's, a program of its own that can't import the SDK.
      'packages/sdk/src/extractor/launch.ts',
      'packages/extractors/typescript-support/src/launch.ts',
      // The local hosts': the VS Code extension's, the Copilot canvas's (one file the CLI installs, whose `launch` is its
      // place) and the GitHub Action's scripts'.
      'packages/integrations/vscode/src/launch.ts',
      'packages/integrations/copilot-canvas/extension.mjs',
      'packages/integrations/github-action/src/launch.mjs',
      // The engine's and the comparator runtime's Node bindings'.
      'packages/engine/js/src/launch.ts',
      'packages/comparators/runtime/js/src/launch.ts',
    ],
    read: path => scriptSource(path) && !scriptTestFile(path),
    // A process module imported or required (`node:child_process`, execa and its kind), or Bun's or Deno's own.
    starts:
      /['"\x60](?:node:)?child_process['"\x60]|['"\x60](?:execa|cross-spawn|nano-spawn|tinyexec|zx)(?:\/[^'"\x60]*)?['"\x60]|\bBun\s*\.\s*(?:spawnSync|spawn|\$)|\bDeno\s*\.\s*(?:Command|run)\b/gu,
    code: scriptCode,
    advice:
      "Start a process with request.run in an extractor, or with the SDK's launchSync or launchFileSync (@githubnext/projections-sdk/extractor, packages/sdk/src/extractor/launch.ts) for what it can't run, which record it for --verbose and the run's log; a host or binding starts one through its own launch module (the chokepoints above)",
  },
  {
    name: 'Python',
    chokepoints: ['packages/cli/python/projections/_launch.py'],
    read: path => pythonSource(path) && !pythonTestFile(path),
    // A call that starts one (subprocess's, os's, pty's, asyncio's), or an import that names one without its module.
    starts: new RegExp(
      [
        String.raw`\bsubprocess\s*\.\s*(?:run|Popen|call|check_call|check_output|getoutput|getstatusoutput)\b`,
        String.raw`\bos\s*\.\s*(?:system|popen|exec[lv]p?e?|spawn[lv]p?e?|posix_spawnp?|fork|forkpty)\b`,
        String.raw`\bpty\s*\.\s*(?:spawn|fork)\b|\bcreate_subprocess_(?:exec|shell)\b`,
        String.raw`^[ \t]*from\s+(?:subprocess|pty)\s+import\b|^[ \t]*import\s+subprocess\s+as\b`,
        String.raw`^[ \t]*from\s+os\s+import\b[^\n]+\b(?:system|popen|exec\w*|spawn\w*|posix_spawn\w*|fork\w*)\b`,
      ].join('|'),
      'gmu',
    ),
    code: pythonCode,
    advice:
      "Start a process with request.run in an extractor; the SDK itself starts one through projections/_launch.py (_launch or _run), which records it for --verbose and the run's log",
  },
  ...cFamilyLanguages,
  ...rubyPhpElixirSwiftLanguages,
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
  const kept = language.code(text)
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
  console.log(
    `Processes: every start goes through its chokepoint in ${counts.join(', ')} (not read: tests and ${exemptions.length} exemptions, tools/scripts/check-processes/exemptions.mjs)`,
  )
}
