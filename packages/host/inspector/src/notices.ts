import {extractionPresence, presenceChange, type ExtractionDocument} from '@githubnext/projections-schemas'
import type {NoticeMemory} from '@githubnext/projections-host'
import {noticeNamed, shortCommit} from './constants.js'

/**
 * Notices for declared inputs a revision lacks (an extraction's `missingInputs`), worded exactly as the CLI words them
 * (`artifact::missing_input_notices`), so a comparison computed here and one the CLI saved say the same thing once.
 * `packages/schemas/fixtures/missing-input-notices.json` holds both to it.
 */

/** `text` as an inline code span of protocol prose. */
function code(text: string): string {
  return `\`${text.replaceAll(/[\x60\\]/gu, character => `\\${character}`)}\``
}

/** How notices name an extraction's revision: `the working tree`, or the commit's first eight hex digits as code. */
export function revisionName(document: ExtractionDocument): string {
  const revision = document.provenance.revision
  return revision.kind === 'working-tree' ? 'the working tree' : code(revision.commit.slice(0, shortCommit))
}

/** The declared inputs an extraction records as missing at its revision. */
export function missingInputs(document: ExtractionDocument | undefined): string[] {
  return [...(document?.extraction.missingInputs ?? [])]
}

/** Missing inputs of one kind, as a notice names them: paths, which don't exist, or patterns (`src/*.ts`), which match no files. */
interface Missing {
  /** `a`, `a` and `b`, or `a`, `b` and `c`, and how many more past {@link noticeNamed}, as code spans. */
  named: string
  one: boolean
  pattern: boolean
}

/** How they are missing, agreeing with them: `doesn't exist`, `match no files`. */
function lacking({one, pattern}: Missing): string {
  if (pattern) return one ? 'matches no files' : 'match no files'
  return one ? "doesn't exist" : "don't exist"
}

/** What is missing, with the verb agreeing: `a` doesn't exist, `src/*.ts` matches no files. */
function clause(group: Missing): string {
  return `${group.named} ${lacking(group)}`
}

/** What a comparison shows of it at the revision that has it. */
function contents({one, pattern}: Missing): string {
  if (pattern) return one ? 'the contents of the files it matches' : 'the contents of the files they match'
  return one ? 'its contents' : 'their contents'
}

/**
 * When a comparison adds or removes what the projection describes (`shown`), and these inputs are what one side lacks:
 * `a` is new at `to`: it doesn't exist at `from`, … for paths, and for patterns `src/*.ts` matches files at `to` but
 * none at `from`, ….
 */
function changed(group: Missing, shown: 'added' | 'removed', from: string, to: string): string {
  const {named, one, pattern} = group
  if (pattern) {
    const [has, lacks] = shown === 'added' ? [to, from] : [from, to]
    return `${named} ${one ? 'matches' : 'match'} files at ${has} but none at ${lacks}, so everything in those files shows as ${shown}.`
  }
  const [be, subject, exists] = one ? ['is', 'it', 'exists'] : ['are', 'they', 'exist']
  const [state, verb] = shown === 'added' ? ['new', lacking(group)] : ['removed', exists]
  return `${named} ${be} ${state} at ${to}: ${subject} ${verb} at ${from}, so everything in ${one ? 'it' : 'them'} shows as ${shown}.`
}

/** `inputs` as notices name them: the paths, then the patterns. */
function missing(inputs: readonly string[]): Missing[] {
  const isPattern = (input: string): boolean => /[*?[]/u.test(input)
  return [false, true].flatMap(pattern => {
    const group = inputs.filter(input => isPattern(input) === pattern)
    if (!group.length) return []
    const names = group.slice(0, noticeNamed).map(code)
    if (group.length > noticeNamed) names.push(`${group.length - noticeNamed} more`)
    const named = names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}` : (names[0] ?? '')
    return [{named, one: group.length === 1, pattern}]
  })
}

/**
 * Missing before, their contents show as added; missing after, as removed; missing on both, nothing to compare. A
 * pattern lacks them when it matches no files. When what the projection describes is absent on one side only
 * (`presenceChange`), the change adds or removes it, and the notice says so.
 */
export function missingInputNotices(before: ExtractionDocument, after: ExtractionDocument): string[] {
  const missingBefore = missingInputs(before)
  const missingAfter = missingInputs(after)
  const both = missingBefore.filter(path => missingAfter.includes(path))
  const {change} = presenceChange(before.extraction, after.extraction)
  const notices: string[] = []
  for (const [paths, side, shown] of [
    [missingBefore.filter(path => !both.includes(path)), before, 'added'],
    [missingAfter.filter(path => !both.includes(path)), after, 'removed'],
  ] as const) {
    for (const group of missing(paths)) {
      notices.push(
        change === shown
          ? changed(group, shown, revisionName(before), revisionName(after))
          : `${clause(group)} at ${revisionName(side)}, so ${contents(group)} show as ${shown}.`,
      )
    }
  }
  for (const group of missing(both)) {
    notices.push(
      `${clause(group)} at ${revisionName(before)} or ${revisionName(after)}, so there is nothing of ${group.one ? 'it' : 'them'} to compare.`,
    )
  }
  return notices
}

/** One revision alone: what it lacks, and when what it describes is absent, that the projection has nothing to show there. */
export function missingInputNotice(document: ExtractionDocument): string | undefined {
  const groups = missing(missingInputs(document))
  if (!groups.length) return undefined
  const revision = revisionName(document)
  return extractionPresence(document.extraction).presence === 'absent'
    ? `Projection ${code(document.projection.id)} has nothing to show at ${revision}: ${groups.map(clause).join(' and ')} there.`
    : groups.map(group => `${clause(group)} at ${revision}, so ${contents(group)} aren't shown.`).join(' ')
}

/** Only a source location: `node:internal/modules/cjs/loader:1607`, `/app/x.js:3:9`, a stack frame or `File "x.py", line 3`. */
function isLocation(line: string): boolean {
  if (line.startsWith('at ') || (line.startsWith('File "') && line.includes('", line '))) return true
  return /^\(?\S*?:\d+(?::\d+)?\)?$/u.test(line) && !/\s/u.test(line)
}
const isCaret = (line: string) => line.includes('^') && /^[\^~ ]+$/u.test(line)
const isNoise = (line: string) =>
  ['note: run with `RUST_BACKTRACE', 'stack backtrace:', 'Require stack:', 'Node.js v'].some(prefix => line.startsWith(prefix)) ||
  (line.startsWith('- ') && isLocation(line.slice(2).replaceAll(' ', '')))
/** `Error: …`, `TypeError: …`, `ModuleNotFoundError: …`, `error[E0425]: …` or `fatal: …`. */
function isError(line: string): boolean {
  const head = /^(?:Uncaught )?([^\s:]+):/u.exec(line)?.[1]?.toLowerCase()
  return Boolean(head && (head.endsWith('error') || head.endsWith('exception') || head.startsWith('error[') || head === 'fatal'))
}

/**
 * The line of a failed process's stderr that says what went wrong, as the CLI picks it (`runtime::diagnostics::reported`):
 * an extractor's own report, the first `Error:`-style line, a Python traceback's last line or a Rust panic's message;
 * never a location, a source excerpt with its caret, or a blank line.
 */
export function reported(stderr: string): string | undefined {
  const lines = stderr.split('\n').map(line => line.trim())
  const panic = lines.findIndex(line => line.startsWith("thread '") && line.includes("' panicked at "))
  if (panic >= 0) {
    const after = lines[panic]!.split("' panicked at ")[1] ?? ''
    if (after.startsWith("'")) {
      const end = after.lastIndexOf("', ")
      if (end > 0) return after.slice(1, end)
    } else {
      const next = lines.slice(panic + 1).find(line => line)
      if (next && !isNoise(next)) return next
    }
  }
  const candidates: {at: number; line: string}[] = []
  lines.forEach((line, at) => {
    if (isCaret(line)) {
      if (candidates.at(-1)?.at === at - 1) candidates.pop()
    } else if (line && !isLocation(line) && !isNoise(line)) candidates.push({at, line})
  })
  const texts = candidates.map(candidate => candidate.line)
  if (lines.includes('Traceback (most recent call last):')) return texts.toReversed().find(isError) ?? texts.at(-1)
  const first = texts[0]
  if (first === undefined || first.startsWith('Extractor ')) return first
  return texts.find(isError) ?? first
}

/**
 * A failure's message as the panel shows it: what the extractor reported, never the absolute path of the process that
 * ran it (`/…/projections exited with exit status: 1: …`), which an older runner put first; the raw output keeps it.
 */
export function failureMessage(message: string): string {
  const line = reported(message.replace(/^(?:[A-Za-z]:)?[\\/]\S*\s+exited with [^:]+: [^:]+(?::\s+|$)/u, ''))
  if (line !== undefined) return line
  // Nothing after the prefix: the process said nothing, so say which one by its name.
  const program = /^(?:[A-Za-z]:)?[\\/](?:\S*[\\/])?([^\\/\s]+)\s+(exited with [^:]+: [^:]+)(?::\s+|$)/u.exec(message)
  return program ? `${program[1]} ${program[2]}` : message.trim()
}

/**
 * How the CLI's notice for a comparison of two saved extractions opens (`compare --before-extraction FILE
 * --after-extraction FILE`, `compare_saved` in packages/cli/src/commands/show.rs): it names the file and revision of
 * each side, and the document keeps it.
 */
const savedSidesNotice = 'Compared saved extractions: '

/**
 * The view's notices, as bands above the stage and as notices About this projection keeps (`aboutNotices`): on a
 * surface that already names the revisions it compares (`InspectorHost.revisionsNamed`, a pull request's page), the
 * CLI's notice naming the saved sides says what the surface says, so it is About this projection's, not a band.
 */
export function noticesAbout(notices: readonly string[], revisionsNamed: boolean): {notices: string[]; aboutNotices?: string[]} {
  if (!revisionsNamed) return {notices: [...notices]}
  const about = notices.filter(notice => notice.startsWith(savedSidesNotice))
  return {notices: notices.filter(notice => !about.includes(notice)), ...(about.length ? {aboutNotices: about} : {})}
}

/**
 * Where the view of a shown document remembers the notices dismissed from it (`ProjectionViewProps.noticeMemory`):
 * under its repository and its own projection's ID, as `storage` says. A view whose repository is unknown (a saved
 * document opened without a runner) remembers them only while the page is open, so it shares nothing with another.
 */
export function noticeMemoryOf(repository: string, projection: string, storage: 'local' | 'page'): NoticeMemory {
  return {key: `inspector:${repository}:${projection}`, storage: repository ? storage : 'page'}
}
