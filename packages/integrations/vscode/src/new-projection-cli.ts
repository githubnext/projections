// What Projections: New Projection… reads of `projections init --json`: the `projections.init` document it printed, or
// the code of the `projections.error` it refused with (decision 0234: never its message's words).

/** What went wrong in `projections init`, so the error can offer its fix. */
export type InitFailure = 'exists' | 'language' | 'other'

/**
 * What went wrong in `projections init`, from the code of the `projections.error` it printed with `--json`
 * (`errorReport`): never from its message's words (decision 0234).
 */
export function initFailure(code: string | undefined): InitFailure {
  if (code === 'PROJECTION_EXISTS') return 'exists'
  else if (code === 'LANGUAGE_REQUIRED') return 'language'
  else return 'other'
}

/** A failure report a CLI run with `--json` printed on stdout: its `projections.error`'s code and message. */
export interface ErrorReport {
  code: string
  message: string
}

/** The failure report a CLI run with `--json` printed (`projections.error`), or undefined when it printed none. */
export function errorReport(stdout: string): ErrorReport | undefined {
  const document = parsed(stdout)
  if (field(document, 'format') !== 'projections.error') return undefined
  const error = field(document, 'error')
  const code = field(error, 'code')
  const message = field(error, 'message')
  if (typeof code !== 'string' || typeof message !== 'string') return undefined
  return {code, message}
}

/** What `projections init --json` printed: the `projections.init` document's text for a person and agent prompt. */
export function initDocument(stdout: string): {text: string; prompt: string} {
  const document = parsed(stdout)
  const text = field(document, 'text')
  const prompt = field(document, 'prompt')
  if (field(document, 'format') !== 'projections.init' || typeof text !== 'string' || typeof prompt !== 'string') {
    throw new TypeError('projections init --json printed no projections.init document')
  }
  return {text, prompt}
}

/** `value`'s `key`, when `value` is an object. */
function field(value: unknown, key: string): unknown {
  return isRecord(value) ? value[key] : undefined
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
}

/**
 * The capabilities `projections --version --json` listed (its `projections.version` document's), or an empty list for
 * a CLI from before it, which prints only its version.
 */
export function listedCapabilities(printed: string): string[] {
  const document = parsed(printed)
  const listed = field(document, 'format') === 'projections.version' ? field(document, 'capabilities') : undefined
  return Array.isArray(listed) ? listed.filter((item): item is string => typeof item === 'string') : []
}

/** `text` as JSON, or undefined when it isn't JSON. */
function parsed(text: string): unknown {
  try {
    return JSON.parse(text)
  } catch {
    return undefined
  }
}

/**
 * What to show a person for a CLI run that failed without a failure report: its last line that names an error (`Error:
 * …`), without the prefix, else its last line. For display alone, never to decide anything.
 */
export function failureMessage(stderr: string): string {
  const lines = stderr
    .split('\n')
    .map(line => line.trim())
    .filter(Boolean)
  const error = lines.find(line => line.startsWith('Error:'))
  return (error ?? lines.at(-1) ?? 'projections init failed').replace(/^Error:\s*/u, '')
}
