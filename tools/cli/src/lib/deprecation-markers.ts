// Deprecation markers in shipped code, and the entry in .deprecations.yaml each names: `@deprecated <text> (deprecations:
// <id>)` in a doc comment, `note = "<text> (deprecations: <id>)"` in Rust's `#[deprecated]`, and each other language's
// marker with the same reference in its message. A marker counts where a line starts with it, so prose that mentions
// one doesn't. Tests, fixtures and vendored code are skipped: their markers are the data the code under test reads.
import {extname} from 'node:path'
import {readText, walk} from './repo.ts'

/** The directory whose code ships, and so whose markers must each name an entry. */
export const markedDirectory = 'packages'

/** How a marker names its entry, in its text. */
export const markerReference = (id: string) => `(deprecations: ${id})`
const reference = /\(deprecations:\s*([a-z][a-z0-9]*(?:-[a-z0-9]+)*)\)/u

export interface Marker {
  file: string
  /** The line the marker starts on. */
  line: number
  /** The entry its text names, if it names one. */
  id: string | undefined
}

/** Where a marker's text ends, from the line it starts on: the lines it spans, joined. */
type Span = (lines: readonly string[], index: number, start: number) => string

/** A marker in one kind of file: where one starts on a line, and how far its text runs. */
interface Rule {
  start: RegExp
  /** Whether the start counts only on a line inside a doc comment (`/** … *\/`). */
  inDoc?: boolean
  span: Span
  /** Whether the span is a marker at all, for a start that only sometimes is (`@available`, `warnings.warn`). */
  is?: (text: string) => boolean
}

/** A doc comment's `@deprecated` tag: up to the next tag or the comment's end. */
const docTag: Span = (lines, index, start) => {
  const first = lines[index]?.slice(start) ?? ''
  if (first.includes('*/')) return first.split('*/')[0] ?? ''
  const parts = [first]
  for (let next = index + 1; next < lines.length; next++) {
    const raw = lines[next] ?? ''
    const [body = '', ...rest] = raw.split('*/')
    const line = body.replace(/^\s*\*?/u, '')
    if (/^\s*@/u.test(line)) break
    parts.push(line)
    if (rest.length) break
  }
  return parts.join(' ')
}

/** Brackets that open and close a marker's arguments. */
const closers: Record<string, string> = {'(': ')', '[': ']', '{': '}'}

/** An attribute or call: from its start to where its brackets close, skipping strings (`quotes` delimit them). */
const bracketed =
  (quotes: string): Span =>
  (lines, index, start) => {
    const text = lines.slice(index).join('\n').slice(start)
    const stack: string[] = []
    let quote: string | undefined
    for (let position = 0; position < text.length; position++) {
      const char = text.charAt(position)
      if (quote !== undefined) {
        if (char === '\\') position++
        else if (char === quote) quote = undefined
      } else if (quotes.includes(char)) quote = char
      else if (char in closers) stack.push(closers[char] ?? '')
      else if (char === stack.at(-1)) {
        stack.pop()
        if (!stack.length) return text.slice(0, position + 1)
      }
    }
    return text
  }

/** A Go `// Deprecated:` paragraph: the comment lines up to a blank one. */
const goParagraph: Span = (lines, index, start) => {
  const parts = [lines[index]?.slice(start) ?? '']
  for (let next = index + 1; next < lines.length; next++) {
    const comment = /^\s*\/\/\s?(.*)$/u.exec(lines[next] ?? '')?.[1]
    if (!comment?.trim()) break
    parts.push(comment)
  }
  return parts.join(' ')
}

/** An Elixir `@deprecated` message: its line, or its heredoc. */
const elixirMessage: Span = (lines, index, start) => {
  const first = lines[index]?.slice(start) ?? ''
  if (!first.includes('"""')) return first
  const close = lines.findIndex((line, position) => position > index && line.includes('"""'))
  return lines.slice(index, close === -1 ? undefined : close + 1).join(' ')
}

/** `text` without its string literals, so a marker's arguments are read apart from its message. */
const unquoted = (text: string) => text.replaceAll(/"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'/gu, '""')

/**
 * A doc comment's deprecated tag where a line of the comment starts with it (after its opening, a leading star or
 * nothing), not in its prose. `markersIn` only tries it on lines inside a doc comment.
 */
const docTagStart = /^\s*(?:\/\*{2,}\s*|\*\s*)?@deprecated\b/u

const rules: Record<string, Rule[]> = {
  ts: [{start: docTagStart, span: docTag, inDoc: true}],
  java: [{start: docTagStart, span: docTag, inDoc: true}],
  kt: [
    {start: docTagStart, span: docTag, inDoc: true},
    {start: /^\s*@Deprecated\s*\(/u, span: bracketed('"')},
  ],
  php: [
    {start: docTagStart, span: docTag, inDoc: true},
    {start: /^\s*#\[\\?Deprecated\b/u, span: bracketed(`"'`)},
  ],
  rs: [{start: /^\s*#\[deprecated\b/u, span: bracketed('"')}],
  cs: [{start: /^\s*\[\s*(?:System\.)?Obsolete(?:Attribute)?\b/u, span: bracketed('"')}],
  swift: [{start: /^\s*@available\s*\(/u, span: bracketed('"'), is: text => /\b(?:deprecated|obsoleted)\b/u.test(unquoted(text))}],
  go: [{start: /^\s*\/\/\s*Deprecated:/u, span: goParagraph}],
  py: [
    {start: /^\s*@(?:\w+\.)*deprecated\s*\(/u, span: bracketed(`"'`)},
    {
      start: /^\s*warnings\.warn\s*\(/u,
      span: bracketed(`"'`),
      is: text => /\b(?:Pending)?DeprecationWarning\b/u.test(unquoted(text)),
    },
  ],
  ex: [{start: /^\s*@deprecated\s/u, span: elixirMessage}],
}

/** Each file extension's language, as `rules` names it. */
const languages: Record<string, string> = {
  '.ts': 'ts',
  '.tsx': 'ts',
  '.mts': 'ts',
  '.cts': 'ts',
  '.js': 'ts',
  '.jsx': 'ts',
  '.mjs': 'ts',
  '.cjs': 'ts',
  '.java': 'java',
  '.kt': 'kt',
  '.php': 'php',
  '.rs': 'rs',
  '.cs': 'cs',
  '.swift': 'swift',
  '.go': 'go',
  '.py': 'py',
  '.ex': 'ex',
  '.exs': 'ex',
}

/** Directories of tests, fixtures and vendored code: their markers are what the code under test reads, not ours. */
const skippedSegment = /^(?:tests?|__tests__|testdata|fixtures|goldens|_?vendor|Tests|spec|e2e|.+\.Tests)$/u
/** Test files beside the code they test. */
const skippedFile =
  /(?:\.(?:test|spec|stories)\.[cm]?[jt]sx?|^tests?\.rs|_tests?\.rs|^test_support\.rs|_test\.go|^test_.*\.py|_test\.py|Tests?\.(?:cs|java|kt|php|swift)|_test\.exs)$/u

/** Whether `path`'s markers must name an entry: shipped code in a language with a marker. */
function isMarked(path: string): boolean {
  const segments = path.split('/')
  const name = segments.pop() ?? ''
  return extname(name) in languages && !skippedFile.test(name) && !segments.some(segment => skippedSegment.test(segment))
}

/** For each line, whether it is inside a doc comment: from a line that opens one (`/**`) to the line that closes it. */
function docCommentLines(lines: readonly string[]): boolean[] {
  let open = false
  return lines.map(line => {
    const opens = !open && /\/\*{2,}(?!\/)/u.test(line)
    const inside = open || opens
    const rest = opens ? line.slice(line.search(/\/\*{2,}/u) + 2) : line
    open = inside && !rest.includes('*/')
    return inside
  })
}

/** The deprecation markers in one file's text, each with the entry it names. */
export function markersIn(file: string, text: string): Marker[] {
  const language = languages[extname(file)]
  const fileRules = language === undefined ? [] : (rules[language] ?? [])
  if (!fileRules.length || !/eprecat|Obsolete|obsoleted/u.test(text)) return []
  const lines = text.split('\n')
  const inDoc = docCommentLines(lines)
  const found: Marker[] = []
  lines.forEach((line, index) => {
    for (const rule of fileRules) {
      if (rule.inDoc && !inDoc[index]) continue
      const match = rule.start.exec(line)
      if (!match) continue
      // A Rust string continued on the next line (`\` at a line's end) reads as one.
      const span = rule
        .span(lines, index, match.index)
        .replaceAll(/\\\n\s*/gu, '')
        .replaceAll(/\s+/gu, ' ')
      if (rule.is && !rule.is(span)) continue
      found.push({file, line: index + 1, id: reference.exec(span)?.[1]})
      break
    }
  })
  return found
}

/** Every deprecation marker in shipped code under `directory`. */
export function deprecationMarkers(root: string, directory = markedDirectory): Marker[] {
  return walk(root, directory, isMarked).flatMap(file => markersIn(file, readText(root, file) ?? ''))
}
