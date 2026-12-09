// Structural verification in the projection step: each projection's verification document (what enforcing its
// rules found in the extraction) goes into the artifact beside the extraction, its violations become annotations
// (on the code their evidence cites, when it cites any), and the summary and comment list unexcepted violations first
// (with why an exception that matched one didn't accept it), then stale, moved and loose exceptions (with what to do),
// then excepted ones.
import {createHash} from 'node:crypto'
import {violationLocator} from './locations.mjs'

const maxDocumentBytes = 32 * 1024 * 1024
// The most annotations one rule adds: GitHub shows only so many a step, and the summary lists the rest.
const maxRuleAnnotations = 20
const sha256 = bytes => createHash('sha256').update(bytes).digest('hex')
const truncate = (value, length) => (value.length <= length ? value : `${value.slice(0, length - 1)}…`)

/** The manifest fields of one batch result's verification, adding its file to `files`: `{verification}`, or none. */
export function withVerification(id, item, files) {
  const {entry, file} = verificationEntry(id, item)
  if (file) files.set(...file)
  return entry ? {verification: entry} : {}
}

/**
 * The artifact entry and file of one batch result's verification, when its projection has rules: the document
 * written beside the extraction, or why the rules couldn't be enforced.
 * @returns {{entry?: object, file?: [string, Buffer]}}
 */
export function verificationEntry(id, item) {
  if (item.verification?.format === 'projections.verification') {
    const bytes = Buffer.from(`${JSON.stringify(item.verification)}\n`)
    if (bytes.length > maxDocumentBytes) throw new Error(`Projection ${id}'s verification document exceeds ${maxDocumentBytes} bytes`)
    const path = `projections/${id}.verification.json`
    return {entry: {path, sha256: sha256(bytes), enforcement: item.verification.enforcement}, file: [path, bytes]}
  }
  if (Array.isArray(item.verificationDiagnostics) && item.verificationDiagnostics.length) {
    const diagnostics = item.verificationDiagnostics.slice(0, 20).map(value => ({
      severity: 'error',
      code: truncate(String(value?.code || 'RUNNER_ERROR'), 100),
      path: truncate(String(value?.path ?? ''), 1024),
      message: truncate(String(value?.message || "The projection's rules couldn't be enforced"), 4096),
    }))
    return {entry: {enforcement: 'fail', diagnostics}}
  }
  return {}
}

// Reading a verification document: `exceptionFindings`, `exceptionAdvice`, `unexceptedViolations`, `ruleOutcome` and
// `rejectionAdvice` are `@githubnext/projections-schemas`' (src/verification.ts). These scripts have no dependencies,
// so they keep this copy, which the tests hold to that one on documents the rules evaluator made.

const plain = text => text
const record = 'projections enforce --record'

/** A rule's stale, moved and loose exceptions: `{exception, problem, renames?}`, in the order the result lists them. */
export function exceptionFindings(result) {
  // Unlike the shared reading, this one tolerates a document whose lists are missing: it reads artifacts other CLIs made.
  const stale = (result.staleExceptions ?? []).map(exception => {
    const renames = (result.movedExceptions ?? []).find(moved => moved.exception === exception)?.renames
    return renames ? {exception, problem: 'moved', renames} : {exception, problem: 'stale'}
  })
  const loose = (result.looseExceptions ?? []).map(exception => ({exception, problem: 'loose'}))
  return [...stale, ...loose]
}

/** What to do about an exception finding, as a sentence; `code` formats IDs, pointers and commands. */
export function exceptionAdvice(finding, code = plain) {
  if (finding.problem === 'moved') {
    const renames = Object.entries(finding.renames ?? {})
      .map(([from, to]) => `${code(from)} → ${code(to)}`)
      .join(', ')
    return `The exception at ${code(finding.exception)} names items the extraction declares renamed (${renames}); ${code(record)} moves it, keeping its reason.`
  }
  if (finding.problem === 'stale') {
    return `The exception at ${code(finding.exception)} matches no violation: the debt it recorded is gone, so remove it (${code(record)}).`
  }
  return `The budget at ${code(finding.exception)} is above the violations it covers: lower it (${code(record)}).`
}

/** A rule's violations no exception accepts. */
export function unexceptedViolations(result) {
  return (result.violations ?? []).filter(violation => violation.exception === undefined)
}

/** How each kind of exception finding is counted in a rule's outcome, in order: `1 stale exception`, `2 loose budgets`. */
const findingNouns = [
  ['stale', 'stale exception', 'stale exceptions'],
  ['moved', 'moved exception', 'moved exceptions'],
  ['loose', 'loose budget', 'loose budgets'],
]

/**
 * What a rule found, in words that agree with its enforcement (the mark beside them): its outcome, then each kind of
 * exception finding that fails it, counted. A rule nothing violates whose exception is stale reads `1 stale exception`,
 * never `pass`; one whose violations exceptions all accept reads `excepted`, never `violation`.
 */
export function ruleOutcome(result) {
  const findings = exceptionFindings(result)
  const counted = findingNouns.flatMap(([problem, one, many]) => {
    const count = findings.filter(finding => finding.problem === problem).length
    return count ? [`${count} ${count === 1 ? one : many}`] : []
  })
  return [outcomeWord(result, counted.length > 0), ...counted].filter(Boolean).join(', ')
}

/**
 * A rule's outcome as a word: none for a pass that exception findings fail, `excepted` for violations exceptions all
 * accept, else the outcome itself.
 */
function outcomeWord(result, failedByFindings) {
  if (result.outcome === 'pass' && failedByFindings) return ''
  if (result.outcome === 'violation' && unexceptedViolations(result).length === 0) return 'excepted'
  return result.outcome
}

/** Why the exception that matched a violation didn't accept it, as a sentence; none when no exception matched it. */
export function rejectionAdvice(violation, code = plain, text = plain) {
  const rejected = violation.rejectedBy
  return rejected && `The entry at ${code(rejected.exception)} matches but doesn't accept it: ${text(rejected.why)}.`
}

/** A violation's message, and why the exception that matched it didn't accept it. */
const described = (violation, code = plain, text = plain) =>
  [text(violation.message), rejectionAdvice(violation, code, text)].filter(Boolean).join(' ')

/**
 * GitHub workflow commands for a manifest's verifications: an error for each unexcepted violation of a failing
 * rule, stale, moved or loose exception and rules file that couldn't be enforced, a warning for each warning, at most
 * `maxRuleAnnotations` per rule. A violation is annotated where its evidence is in the code ([violationLocator],
 * reading the projection's extraction from `extractions`, by projection ID, and asking `isFile` whether a path is a
 * file in the checkout), else on the rules file, like everything else.
 */
export function verificationAnnotations(manifest, verifications, {extractions = new Map(), isFile = () => false} = {}) {
  const escape = value => String(value).replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')
  const property = value => escape(value).replaceAll(':', '%3A').replaceAll(',', '%2C')
  const located = (location, rules) => {
    if (!location) return `file=${rules}`
    const file = `file=${property(location.file)}`
    return location.line ? `${file},line=${location.line}` : file
  }
  const lines = []
  for (const projection of manifest.projections) {
    const verification = projection.verification
    if (!verification) continue
    for (const diagnostic of verification.diagnostics ?? []) {
      lines.push(`::error title=${property(`Structural rules of ${projection.id}`)}::${escape(diagnostic.message)}`)
    }
    const document = verifications.get(projection.id)
    if (!document) continue
    const file = property(document.rules.path)
    const locate = violationLocator(extractions.get(projection.id), document.rules.path, isFile)
    const exceptions = document.exceptions?.message
    if (exceptions) lines.push(`::warning file=${file},title=${property(`Exceptions of ${projection.id}`)}::${escape(exceptions)}`)
    for (const result of document.results) {
      if (result.enforcement === 'pass') continue
      const level = result.enforcement === 'fail' ? 'error' : 'warning'
      const title = property(`Rule ${result.rule} (${projection.id})`)
      const messages = [
        ...unexceptedViolations(result).map(violation => ({message: described(violation), violation})),
        ...(result.error ? [{message: result.error}] : []),
        ...exceptionFindings(result).map(finding => ({message: exceptionAdvice(finding)})),
        ...(result.outcome === 'inconclusive' ? [{message: `Inconclusive: ${(result.missing ?? []).join('; ')}`}] : []),
      ]
      for (const {message, violation} of messages.slice(0, maxRuleAnnotations)) {
        const location = violation && locate(violation)
        lines.push(`::${level} ${located(location, file)},title=${title}::${escape(message)}`)
      }
    }
  }
  return lines
}

/** How many projections' verifications fail. */
export function failedVerifications(manifest) {
  return manifest.projections.filter(projection => projection.verification?.enforcement === 'fail').length
}

/**
 * The summary's structural rules section: each projection's enforcement, its unexcepted violations, stale and loose
 * exceptions, and its excepted violations collapsed. `text` escapes repository text for Markdown.
 */
export function verificationMarkdown(manifest, verifications, {text, code}) {
  const entries = manifest.projections.filter(projection => projection.verification)
  if (!entries.length) return []
  const mark = {pass: '✅', warn: '⚠️', fail: '❌'}
  const lines = ['', '#### Structural rules', '']
  for (const projection of entries) {
    const document = verifications.get(projection.id)
    const enforcement = projection.verification.enforcement
    if (!document) {
      const messages = (projection.verification.diagnostics ?? []).map(diagnostic => text(diagnostic.message)).join('; ')
      lines.push(`- ${mark.fail} ${code(projection.id)}: the rules couldn't be enforced: ${messages}`)
      continue
    }
    const results = document.results
    const failing = results.filter(result => result.enforcement !== 'pass')
    lines.push(
      `- ${mark[enforcement]} ${code(projection.id)}: ${enforcement}, ${results.length} rules in ${code(document.rules.path)}${failing.length ? '' : ', all pass'}`,
    )
    if (document.exceptions?.message) lines.push(`  - ${text(document.exceptions.message)}`)
    for (const result of failing) {
      lines.push(`  - ${mark[result.enforcement]} ${code(result.rule)} (${result.level}): ${ruleOutcome(result)}`)
      const unexcepted = unexceptedViolations(result)
      for (const violation of unexcepted.slice(0, 10)) lines.push(`    - ${described(violation, code, text)}`)
      if (unexcepted.length > 10) lines.push(`    - … and ${unexcepted.length - 10} more`)
      if (result.error) lines.push(`    - ${text(result.error)}`)
      for (const finding of exceptionFindings(result)) lines.push(`    - ${exceptionAdvice(finding, code)}`)
    }
    const excepted = results.flatMap(result => (result.violations ?? []).filter(violation => violation.exception))
    if (excepted.length) {
      lines.push(`  <details><summary>${excepted.length} excepted</summary>`, '')
      for (const violation of excepted.slice(0, 50)) lines.push(`  - ${text(violation.message)} (${text(violation.reason ?? '')})`)
      lines.push('', '  </details>')
    }
  }
  return lines
}
