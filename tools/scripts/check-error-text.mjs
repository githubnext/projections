// Code never branches on words (.decisions/0234-code-never-branches-on-words.md): a failure or outcome from Projections'
// own CLI, Engine, SDKs or hosts is read from a code, a typed error, a JSON field or an exit status, never from a
// message's wording. This finds code that matches message text (stderr, stdout, an error's message) and fails for any
// match .error-text.yaml doesn't allow with its reason, as `path:line: message` problems. An entry that no longer
// matches fails too, so the list only shrinks.
// Usage: node tools/scripts/check-error-text.mjs
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parse} from 'yaml'

const root = fileURLToPath(new URL('../../', import.meta.url))
const allowlistFile = '.error-text.yaml'

/** What holds a message's words: a process's output, an error or what something said. */
const said = String.raw`(?:stderr|stdout|message|messages|said|reason|err|error|failure)`
/** A way of finding words in a string. */
const jsFinds = String.raw`(?:includes|startsWith|endsWith|match|matchAll|search|indexOf|lastIndexOf)`
const rustFinds = String.raw`(?:contains|starts_with|ends_with|strip_prefix|strip_suffix|find|rfind)`
/**
 * What is only ever words, compared whole: a message or a process's output. Not `reason` or `error`, which are often
 * codes, whose comparison with a literal is what decision 0234 asks for.
 */
const shown = String.raw`(?:stderr|stdout|message)`
/** A string literal with words in it (not `''`, which only asks whether there are any), and the trimming a comparison may apply first. */
const jsLiteral = String.raw`(?:'[^']+'|"[^"]+"|\x60[^\x60$]+\x60)`
/** Not the operand of `typeof`, whose comparison is with a type's name. */
const notTypeof = String.raw`(?<!typeof\s+[\w.?]*)`
const jsTrimmed = String.raw`(?:\s*(?:\?\.|\.)\s*trim(?:Start|End)?\(\))?`
const rustTrimmed = String.raw`(?:\s*\.\s*trim(?:_start|_end)?\(\))?`

/** The patterns that read words, by the files they apply to, each with what it finds. */
export const rules = [
  {
    files: /\.[cm]?[jt]sx?$/u,
    pattern: new RegExp(String.raw`\b${said}\s*(?:\?\.|\.)\s*${jsFinds}\s*\(`, 'u'),
    what: 'matches the words of a message or of what a process printed',
  },
  {
    files: /\.[cm]?[jt]sx?$/u,
    pattern: new RegExp(String.raw`\.(?:test|exec)\s*\(\s*(?:String\()?[\w.?]*\b${said}\b`, 'u'),
    what: 'tests a regular expression against a message or what a process printed',
  },
  {
    files: /\.rs$/u,
    pattern: new RegExp(String.raw`\b${said}(?:\(\))?\s*\.\s*${rustFinds}\s*\(`, 'u'),
    what: 'matches the words of a message or of what a process printed',
  },
  {
    files: /\.rs$/u,
    pattern: new RegExp(String.raw`(?:\.to_string\(\)|format!\(\s*"\{[a-z_]*(?::#)?\}"\s*\))\s*\.\s*${rustFinds}\s*\(`, 'u'),
    what: "matches the words of an error's Display",
  },
  {
    files: /\.[cm]?[jt]sx?$/u,
    pattern: new RegExp(
      String.raw`${notTypeof}\b${shown}${jsTrimmed}\s*[!=]==?\s*${jsLiteral}|${jsLiteral}\s*[!=]==?\s*[\w.?]*\b${shown}\b`,
      'u',
    ),
    what: 'compares a message or what a process printed with words',
  },
  {
    files: /\.rs$/u,
    pattern: new RegExp(
      String.raw`(?:\b${shown}|\.to_string\(\))${rustTrimmed}\s*[!=]=\s*"[^"]|"[^"]*[^"\\]"\s*[!=]=\s*[\w.]*(?:\b${shown}\b|\.to_string\(\))`,
      'u',
    ),
    what: "compares a message, what a process printed or an error's Display with words",
  },
  {
    files: /(?:\.ya?ml|\.sh)$/u,
    pattern: /==\s*\*"[^"]*"\*/u,
    what: "matches a command's output by a substring",
  },
]

/** Paths never checked: tests (which may assert a message's wording), generated and vendored code, fixtures. */
const skipped =
  /(?:^|\/)(?:node_modules|dist|target|vendor|fixtures|goldens|tests?|__tests__)\/|\.(?:test|spec)\.[cm]?[jt]sx?$|(?:^|[/_])tests\.rs$|^packages\/cli\/node\/extractor\.mjs$|^tools\/scripts\/check-error-text\.mjs$/u

/** An attribute line, such as `#[cfg(test)]` or `#[allow(…)]`. */
const attribute = /^\s*#\[/u
/** How much deeper in braces `line` leaves its code (strings and comments aren't told apart). */
const depth = line => (line.match(/\{/gu)?.length ?? 0) - (line.match(/\}/gu)?.length ?? 0)

/**
 * The index after the item `#[cfg(test)]` at `start` marks in `lines`: past its other attributes, then one line (`mod
 * tests;`) or, when that line opens a brace, through the line that closes it.
 */
const afterTestItem = (lines, start) => {
  let index = start + 1
  while (index < lines.length && attribute.test(lines[index])) index += 1
  let open = 0
  for (; index < lines.length; index += 1) {
    open += depth(lines[index])
    if (open <= 0) break
  }
  return index + 1
}

/** A Rust file's lines with each test-only item (`#[cfg(test)]`, a test module included) blanked, so lines keep their numbers. */
const withoutTests = lines => {
  const kept = [...lines]
  for (let index = 0; index < kept.length; index += 1) {
    if (!/^\s*#\[cfg\(test\)\]/u.test(kept[index])) continue
    const end = afterTestItem(kept, index)
    kept.fill('', index, end)
    index = end - 1
  }
  return kept
}

/**
 * `lines` as statements a chain may span: a line that continues a method chain (`.includes(…)`, `?.startsWith(…)`) is
 * joined to the one before, at that one's line number.
 */
const statements = lines => {
  const joined = []
  for (const [index, text] of lines.entries()) {
    const previous = joined.at(-1)
    if (previous && /^\s*\??\./u.test(text)) previous.text += text.trim()
    else joined.push({line: index + 1, text})
  }
  return joined
}

/**
 * Every line of `files` (repository-relative paths, read from `read`) a rule matches: `{path, line, text, what}`.
 * @param {string[]} files
 * @param {(path: string) => string} read
 */
export function findings(files, read) {
  const found = []
  for (const path of files) {
    if (skipped.test(path)) continue
    const applying = rules.filter(rule => rule.files.test(path))
    if (!applying.length) continue
    const all = read(path).split('\n')
    const lines = path.endsWith('.rs') ? withoutTests(all) : all
    for (const {line, text} of statements(lines)) {
      const rule = applying.find(candidate => candidate.pattern.test(text))
      if (rule) found.push({path, line, text: text.trim(), what: rule.what})
    }
  }
  return found
}

/**
 * The problems of `found` against `allowed` (`.error-text.yaml`'s entries, `{path, match, kind, reason}`): a finding
 * no entry allows (one for its path whose `match` is in its line), and an entry that allows nothing.
 */
export function problems(found, allowed) {
  const used = new Set()
  const result = []
  for (const finding of found) {
    const entry = allowed.find(candidate => candidate.path === finding.path && finding.text.includes(candidate.match))
    if (entry) used.add(entry)
    else {
      result.push(
        `${finding.path}:${finding.line}: ${finding.what}; read a code, a typed error, a JSON field or an exit status instead (decision 0234), or allow it in ${allowlistFile} with why: ${finding.text}`,
      )
    }
  }
  for (const entry of allowed.filter(candidate => !used.has(candidate))) {
    result.push(`${allowlistFile}: ${entry.path} no longer reads ${JSON.stringify(entry.match)}; remove the entry`)
  }
  return result
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const files = execFileSync('git', ['ls-files', '-z'], {cwd: root, encoding: 'utf8'}).split('\0').filter(Boolean)
  const read = path => {
    try {
      return readFileSync(join(root, path), 'utf8')
    } catch {
      return ''
    }
  }
  const allowed = parse(readFileSync(join(root, allowlistFile), 'utf8'))?.allow ?? []
  const found = findings(files, read)
  const failed = problems(found, allowed)
  for (const problem of failed) console.error(problem)
  if (failed.length) process.exitCode = 1
  else console.log(`${found.length} reads of message text, each allowed in ${allowlistFile} with why`)
}
