// Structural verification in the projection step: each projection's verification document (what enforcing its
// rules found in the extraction) goes into the artifact beside the extraction, its violations become annotations,
// and the summary and comment list unexcepted violations first, then stale and loose exceptions, then excepted ones.
import {createHash} from 'node:crypto'

const maxDocumentBytes = 32 * 1024 * 1024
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

const unexcepted = result => (result.violations ?? []).filter(violation => !violation.exception)

/**
 * GitHub workflow commands for a manifest's verifications: an error for each unexcepted violation of a failing
 * rule, stale or loose exception and rules file that couldn't be enforced, a warning for each warning.
 */
export function verificationAnnotations(manifest, verifications) {
  const escape = value => String(value).replaceAll('%', '%25').replaceAll('\r', '%0D').replaceAll('\n', '%0A')
  const property = value => escape(value).replaceAll(':', '%3A').replaceAll(',', '%2C')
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
    const exceptions = document.exceptions?.message
    if (exceptions) lines.push(`::warning file=${file},title=${property(`Exceptions of ${projection.id}`)}::${escape(exceptions)}`)
    for (const result of document.results) {
      if (result.enforcement === 'pass') continue
      const level = result.enforcement === 'fail' ? 'error' : 'warning'
      const title = property(`Rule ${result.rule} (${projection.id})`)
      const messages = [
        ...unexcepted(result).map(violation => violation.message),
        ...(result.error ? [result.error] : []),
        ...result.staleExceptions.map(
          pointer => `The exception at ${pointer} matches no violation: remove it (projections enforce --record).`,
        ),
        ...result.looseExceptions.map(
          pointer => `The budget at ${pointer} is above the violations it covers: lower it (projections enforce --record).`,
        ),
        ...(result.outcome === 'inconclusive' ? [`Inconclusive: ${(result.missing ?? []).join('; ')}`] : []),
      ]
      for (const message of messages.slice(0, 20)) lines.push(`::${level} file=${file},title=${title}::${escape(message)}`)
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
      lines.push(`  - ${mark[result.enforcement]} ${code(result.rule)} (${result.level}): ${result.outcome}`)
      for (const violation of unexcepted(result).slice(0, 10)) lines.push(`    - ${text(violation.message)}`)
      if (unexcepted(result).length > 10) lines.push(`    - … and ${unexcepted(result).length - 10} more`)
      if (result.error) lines.push(`    - ${text(result.error)}`)
      for (const pointer of result.staleExceptions) lines.push(`    - Stale exception ${code(pointer)}: remove it`)
      for (const pointer of result.looseExceptions) lines.push(`    - Loose budget ${code(pointer)}: lower it`)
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
