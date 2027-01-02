// Code never branches on words (.decisions/0234-code-never-branches-on-words.md): a failure or outcome from Projections'
// own CLI, Engine, SDKs or hosts is read from a code, a typed error, a JSON field or an exit status, never from a
// message's wording. This finds code that searches or compares message text (stderr, stdout, an error's message),
// anywhere in a file and however its lines break, and fails for any read .error-text.yaml doesn't allow with its reason,
// as `path:line: message` problems. An entry allows the one read it is on or nearest to, so a second read beside an
// allowed one still fails; an entry that allows nothing fails too, so the list only shrinks.
// Usage: node tools/scripts/check-error-text.mjs
import {execFileSync} from 'node:child_process'
import {readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {parse} from 'yaml'
import {codeOf} from './error-text-code.mjs'
import {withoutTests} from './error-text-rust.mjs'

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
/** A string literal on one line with words in it (not `''`, which only asks whether there are any). */
const jsLiteral = String.raw`(?:'(?:[^'\\\n]|\\.)+'|"(?:[^"\\\n]|\\.)+"|\x60(?:[^\x60\\$\n]|\\.)+\x60)`
const rustLiteral = String.raw`(?:"(?:[^"\\\n]|\\.)+"|b?r#*"[^"\n]+"#*)`
/** Not the operand of `typeof`, whose comparison is with a type's name. */
const notTypeof = String.raw`(?<!typeof\s+[\w.?\s]*)`
/** What a read may do to the words first, trimming or folding their case, which leaves them words. */
const jsTrimmed = String.raw`(?:\s*(?:\?\.|\.)\s*(?:trim(?:Start|End)?|to(?:Locale)?(?:Lower|Upper)Case)\s*\(\s*\))*`
const rustTrimmed = String.raw`(?:\s*\.\s*(?:trim(?:_start|_end)?|to(?:_ascii)?_(?:lower|upper)case)\s*\(\s*\))*`
/** The fields a value's words are reached through (`result.`, `error?.`), however their lines break. */
const jsPath = String.raw`(?:\w+\s*(?:\?\.|\.)\s*)*`
const rustPath = String.raw`(?:\w+(?:\(\s*\))?\s*\.\s*)*`
/** What a Rust Display is called on: a value, a field or what a call returns (`make_error()`). */
const rustReceiver = String.raw`(?:\w+(?:\s*\([^()\n]*\))?\s*\.\s*)*\w+(?:\s*\([^()\n]*\))?`
/** An error's Display in Rust: `.to_string()`, or `format!("{error}")` and its alternate form. */
const rustDisplay = String.raw`(?:\.\s*to_string\s*\(\s*\)|format!\(\s*"\{[a-z_]*(?::#)?\}"\s*\))`
/** A shell variable that holds a command's output or a message, quoted or not. */
const shellOutput = String.raw`"?\$\{?(?:stderr|stdout|output|message|error|err)\}?"?`
/** A shell string literal with words in it, and no glob (which the substring rule reads). */
const shellLiteral = String.raw`(?:"[^"$*\n]+"|'[^'*\n]+')`
/** The end of an operand: no field, index or call follows (`message.type` is a field of a message, not its words). */
const operandEnds = String.raw`(?!\s*(?:\?\.|\.|\[|\())`

const scripts = /\.[cm]?[jt]sx?$/u
const rust = /\.rs$/u
const shell = /(?:\.ya?ml|\.sh)$/u

/** The patterns that read words, by the files they apply to, each with what it finds. */
export const rules = [
  {
    files: scripts,
    pattern: String.raw`\b${said}${jsTrimmed}\s*(?:\?\.|\.)\s*${jsFinds}\s*\(`,
    what: 'matches the words of a message or of what a process printed',
  },
  {
    files: scripts,
    pattern: String.raw`\.\s*(?:test|exec)\s*\(\s*(?:String\s*\(\s*)?${jsPath}${said}\b`,
    what: 'tests a regular expression against a message or what a process printed',
  },
  {
    files: scripts,
    pattern: String.raw`${notTypeof}\b${shown}${jsTrimmed}\s*[!=]==?\s*${jsLiteral}|${jsLiteral}\s*[!=]==?\s*${jsPath}${shown}\b${jsTrimmed}${operandEnds}`,
    what: 'compares a message or what a process printed with words',
  },
  {
    files: rust,
    pattern: String.raw`\b${said}(?:\(\))?${rustTrimmed}\s*\.\s*${rustFinds}\s*\(`,
    what: 'matches the words of a message or of what a process printed',
  },
  {
    files: rust,
    pattern: String.raw`${rustDisplay}${rustTrimmed}\s*\.\s*${rustFinds}\s*\(`,
    what: "matches the words of an error's Display",
  },
  {
    files: rust,
    pattern: String.raw`(?:\b${shown}|${rustDisplay})${rustTrimmed}\s*[!=]=\s*(?:"[^"]|b?r#*"[^"])|${rustLiteral}\s*[!=]=\s*(?:${rustPath}${shown}\b|${rustReceiver}\s*${rustDisplay}|${rustDisplay})${rustTrimmed}${operandEnds}`,
    what: "compares a message, what a process printed or an error's Display with words",
  },
  {
    files: shell,
    pattern: String.raw`(?:==?|!=)\s*\*"[^"\n]*"\*|${shellOutput}\s+(?:==?|!=)\s*(?:\*'[^'\n]*'\*|\*[^\s*"'\]]+\*)`,
    what: "matches a command's output by a substring",
  },
  {
    files: shell,
    pattern: String.raw`${shellOutput}\s+(?:==?|!=)\s+${shellLiteral}|${shellLiteral}\s+(?:==?|!=)\s+${shellOutput}`,
    what: "compares a command's output or a message with words",
  },
].map(rule => ({...rule, pattern: new RegExp(rule.pattern, 'gu')}))

/** Paths never checked: tests (which may assert a message's wording), generated and vendored code, fixtures. */
const skipped =
  /(?:^|\/)(?:node_modules|dist|target|vendor|fixtures|goldens|tests?|__tests__)\/|\.(?:test|spec)\.[cm]?[jt]sx?$|(?:^|[/_])tests\.rs$|^packages\/cli\/node\/extractor\.mjs$|^tools\/scripts\/(?:check-error-text|error-text-rust|error-text-code|error-text-script|error-text-literals|error-text-shell|error-text-workflow)\.mjs$/u

/**
 * Each match in `source` of the rules that apply that starts in its code (`isCode`), by where it starts; of two that
 * overlap, the earlier is kept. Matches outside code go first, so one in a comment hides none beside it.
 */
function matches(source, applying, isCode) {
  const all = applying.flatMap(rule =>
    [...source.matchAll(rule.pattern)]
      .filter(match => isCode(match.index))
      .map(match => ({start: match.index, end: match.index + match[0].length, what: rule.what})),
  )
  all.sort((left, right) => left.start - right.start)
  const kept = []
  for (const match of all) {
    if (!kept.length || match.start >= kept.at(-1).end) kept.push(match)
  }
  return kept
}

/**
 * Every read of words in `files` (repository-relative paths, read from `read`): `{path, line, start, end, context,
 * text, what}`, where `start` and `end` are its offsets in the file, `context` the whole lines it is on (`{start, text}`)
 * and `text` those lines as one, for a person.
 * @param {string[]} files
 * @param {(path: string) => string} read
 */
export function findings(files, read) {
  const found = []
  for (const path of files) {
    if (skipped.test(path)) continue
    const applying = rules.filter(rule => rule.files.test(path))
    if (!applying.length) continue
    const original = read(path)
    const source = rust.test(path) ? withoutTests(original) : original
    const {blanked, isCode} = codeOf(path, source)
    for (const {start, end, what} of matches(blanked, applying, isCode)) {
      const from = source.lastIndexOf('\n', start - 1) + 1
      const to = source.indexOf('\n', end)
      const text = source.slice(from, to < 0 ? source.length : to)
      const line = source.slice(0, start).split('\n').length
      const oneLine = text
        .split('\n')
        .map(part => part.trim())
        .join(' ')
      found.push({path, line, start, end, context: {start: from, text}, text: oneLine, what})
    }
  }
  return found
}

/** How far `finding` is from the text at `[start, end)` in its file: 0 when they overlap. */
const distance = (finding, start, end) => Math.max(0, start - finding.end, finding.start - end)

/**
 * The findings each of `allowed`'s entries allows: at each place its `match` is in a finding's lines, the finding on
 * those lines nearest to it.
 */
function allowances(found, allowed) {
  const allows = new Map()
  for (const entry of allowed) {
    const places = new Set()
    for (const finding of found.filter(candidate => candidate.path === entry.path)) {
      for (let at = finding.context.text.indexOf(entry.match); at >= 0; at = finding.context.text.indexOf(entry.match, at + 1)) {
        places.add(finding.context.start + at)
      }
    }
    const allowing = new Set()
    for (const place of places) {
      const end = place + entry.match.length
      const near = found.filter(
        finding =>
          finding.path === entry.path && place >= finding.context.start && end <= finding.context.start + finding.context.text.length,
      )
      near.sort((left, right) => distance(left, place, end) - distance(right, place, end))
      if (near.length) allowing.add(near[0])
    }
    allows.set(entry, allowing)
  }
  return allows
}

/**
 * The problems of `found` against `allowed` (`.error-text.yaml`'s entries, `{path, match, count?, kind, reason}`): a
 * read no entry allows, an entry that allows none, and one beside more or fewer reads than its `count` (1 unless it
 * says), so another copy of an allowed read fails.
 */
export function problems(found, allowed) {
  const allows = allowances(found, allowed)
  const allowedReads = new Set([...allows.values()].flatMap(set => [...set]))
  const result = []
  for (const finding of found.filter(candidate => !allowedReads.has(candidate))) {
    result.push(
      `${finding.path}:${finding.line}: ${finding.what}; read a code, a typed error, a JSON field or an exit status instead (decision 0234), or allow it in ${allowlistFile} with why: ${finding.text}`,
    )
  }
  for (const [entry, allowing] of allows) {
    const count = entry.count ?? 1
    if (!allowing.size) result.push(`${allowlistFile}: ${entry.path} no longer reads ${JSON.stringify(entry.match)}; remove the entry`)
    else if (allowing.size !== count) {
      result.push(
        `${allowlistFile}: ${entry.path} reads ${JSON.stringify(entry.match)} ${allowing.size} times, but its entry allows ${count}: a new read needs an entry of its own with why`,
      )
    }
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
